use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    AUTO_KW, BOOL_KW, CHAR_KW, CLASS_SPEC, CONVERSION_NAME, DESTRUCTOR_NAME, DOUBLE_KW, ENUM_SPEC, FLOAT_KW,
    INT_KW, LONG_KW, POINTER_DECLARATOR, REFERENCE_DECLARATOR, SHORT_KW, SIGNED_KW, SPECIFIERS, TYPEDEF_NAME,
    UNSIGNED_KW, VOID_KW,
};
use tx0_ir::{Span, Terminator};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::cxx::{class_name, declarator_name, function_declarator, segments};
use crate::flow::Flow;

/// A function declared to return a value in which some path reaches the closing brace:
/// the caller then uses a value that was never returned, which is undefined in C++, and
/// compilers may assume that such a path is never taken.
///
/// ```cpp
/// int sign(int x) {
///     if (x > 0)
///         return 1;
///     if (x < 0)
///         return -1;
/// }   // sign(0) returns nothing
/// ```
///
/// The rule follows each function through the shared IR, so a path that ends in a
/// `throw`, in a call that does not return, such as `std::abort` or `std::terminate`, or
/// in a function declared `[[noreturn]]` in the file or, with the translation-unit view,
/// in its headers, does not count, nor does a path that the conditions on it rule out. A
/// function that calls one declared `[[noreturn]]` inside a namespace or class is left
/// alone, and so is one whose last statement leaves open whether the end is reached: a
/// `switch` without `default` whose cases cover the values the author expects, often every
/// enumerator, an `if constexpr`, or a call of a function that is no member and may not
/// return, as one that throws.
/// Only some return types are known to hold a value: types written with keywords other
/// than `void`, pointers and references, types of the standard library written with
/// `std::` and no template arguments, a few class templates of it such as `std::vector`,
/// and classes and enums the file defines. Aliases such as `std::enable_if_t<...>` may
/// stand for `void`. `auto` and names of other headers, which
/// may stand for `void`, are left alone, and so is `main`, which returns 0 at its end. In
/// the file as written, a function that calls something neither the file nor the C library
/// declares is left alone, since it may be a macro that returns or a function that does
/// not.
pub(crate) struct MissingReturnValue(RuleInfo);

impl MissingReturnValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-return-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function that returns a value can reach its end without a return statement",
        ))
    }
}

impl Default for MissingReturnValue {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of a function definition that certainly returns a value, for the message.
fn returns_value(def: SyntaxNode<'_>, defined: &[&[u8]]) -> Option<String> {
    let function = function_declarator(def)?;
    let name = declarator_name(function)?;
    if name.kind() == DESTRUCTOR_NAME {
        return None;
    }
    let shown = crate::cxx::last_name(name).map_or_else(
        || String::from_utf8_lossy(name.text()).into_owned(),
        |(n, _)| String::from_utf8_lossy(n).into_owned(),
    );
    if shown == "main" {
        return None;
    }
    if name.kind() == CONVERSION_NAME {
        return Some(shown);
    }
    // A pointer or reference between the function and the definition: `int *f()`.
    let indirect = function
        .ancestors()
        .skip(1)
        .take_while(|a| *a != def)
        .any(|a| a.kind() == POINTER_DECLARATOR || a.kind() == REFERENCE_DECLARATOR);
    let specifiers = def.child(SPECIFIERS)?;
    if specifiers.child_token(AUTO_KW).is_some() || function.child(tx0_cpp::kind::TRAILING_RETURN).is_some() {
        return None;
    }
    if indirect {
        return Some(shown);
    }
    if specifiers.child_token(VOID_KW).is_some() {
        return None;
    }
    let keyword = specifiers.child_tokens().any(|t| {
        [INT_KW, CHAR_KW, LONG_KW, SHORT_KW, SIGNED_KW, UNSIGNED_KW, FLOAT_KW, DOUBLE_KW, BOOL_KW]
            .contains(&t.kind())
    });
    let named =
        specifiers.children().filter(|c| c.kind() != tx0_cpp::kind::ATTRIBUTE_SPEC).collect::<Vec<_>>();
    let known = match named.as_slice() {
        [] => keyword,
        [type_name] if type_name.kind() == TYPEDEF_NAME && !keyword => {
            let inner = type_name.first_child().unwrap_or(*type_name);
            match segments(inner).as_deref() {
                // `std::size_t`, or a class template that is never `void`; aliases such as
                // `std::enable_if_t<...>` or `typename std::enable_if<...>::type` may be.
                Some([std, name]) if *std == b"std" => {
                    type_name.child_token(tx0_cpp::kind::TYPENAME_KW).is_none()
                        && (!has_template_args(inner) || VALUE_TEMPLATES.contains(name))
                }
                Some([one]) => defined.contains(one),
                _ => false,
            }
        }
        _ => false,
    };
    known.then_some(shown)
}

/// Class templates of the standard library that are never `void`.
const VALUE_TEMPLATES: &[&[u8]] = &[
    b"array",
    b"basic_string",
    b"deque",
    b"function",
    b"list",
    b"map",
    b"multimap",
    b"multiset",
    b"optional",
    b"pair",
    b"set",
    b"shared_ptr",
    b"tuple",
    b"unique_ptr",
    b"unordered_map",
    b"unordered_set",
    b"variant",
    b"vector",
    b"weak_ptr",
];

/// Whether a qualified name has template arguments in some part.
fn has_template_args(name: SyntaxNode<'_>) -> bool {
    name.kind() == tx0_cpp::kind::TEMPLATE_ID
        || name.descendants().any(|n| n.kind() == tx0_cpp::kind::TEMPLATE_ID)
}

/// The names of the functions that the tree declares `[[noreturn]]`, `_Noreturn` or
/// `__attribute__((noreturn))`, at any depth of namespaces and classes.
fn noreturn_functions(tree: &tx0_syntax::SyntaxTree) -> Vec<&[u8]> {
    let mut out: Vec<&[u8]> = Vec::new();
    for token in tree.root().tokens() {
        if !matches!(token.text(), b"noreturn" | b"__noreturn__" | b"_Noreturn" | b"__noreturn") {
            continue;
        }
        let Some(declaration) = token
            .parent()
            .ancestors()
            .find(|a| a.kind() == tx0_cpp::kind::FUNCTION_DEF || a.kind() == tx0_cpp::kind::DECLARATION)
        else {
            continue;
        };
        let Some(name) =
            function_declarator(declaration).and_then(declarator_name).and_then(crate::cxx::last_name)
        else {
            continue;
        };
        out.push(name.0);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether the last statement of a body leaves open whether its end is reached: a
/// `switch` without `default`, whose cases cover every value the author expects, often each
/// enumerator; an `if constexpr` whose branches the compiler picks; or a call of a function
/// that is no member, which may not return, as `folly::assume_unreachable()` or a
/// `throw_error(...)` of a header.
fn ends_open(def: SyntaxNode<'_>) -> bool {
    use tx0_cpp::kind::{
        CALL_EXPR, CONSTEXPR_KW, DEFAULT_LABEL, EXPR_STMT, FIELD_EXPR, IF_STMT, SWITCH_STMT,
    };
    let Some(body) = crate::cxx::body(def) else { return false };
    let Some(last) = body.children().last() else { return false };
    match last.kind() {
        k if k == SWITCH_STMT => !last.descendants().any(|n| {
            n.kind() == DEFAULT_LABEL && n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(last)
        }),
        k if k == IF_STMT => last.child_token(CONSTEXPR_KW).is_some(),
        k if k == EXPR_STMT => last
            .first_child()
            .map(crate::syntax::unparen)
            .filter(|c| c.kind() == CALL_EXPR)
            .and_then(tx0_syntax::SyntaxNode::first_child)
            .is_some_and(|callee| callee.kind() != FIELD_EXPR),
        _ => false,
    }
}

impl Rule for MissingReturnValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        let tree = flow.tree(cx);
        // The classes and enums the tree defines, with a body.
        let mut defined: Vec<&[u8]> = tree
            .root()
            .descendants()
            .filter(|n| {
                (n.kind() == CLASS_SPEC && n.child(tx0_cpp::kind::MEMBER_LIST).is_some())
                    || (n.kind() == ENUM_SPEC && n.child(tx0_cpp::kind::ENUMERATOR_LIST).is_some())
            })
            .filter_map(|n| {
                if n.kind() == CLASS_SPEC {
                    class_name(n)
                } else {
                    n.child(tx0_cpp::kind::NAME)
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .map(tx0_syntax::SyntaxToken::text)
                }
            })
            .collect();
        defined.sort_unstable();
        defined.dedup();
        let noreturn = noreturn_functions(tree);
        let mut found: Vec<(Span, String)> = Vec::new();
        for (node, body) in flow.lowered_bodies() {
            let def = tree.node(node);
            let Some(name) = returns_value(def, &defined) else { continue };
            if ends_open(def)
                || (!noreturn.is_empty() && def.tokens().any(|t| noreturn.binary_search(&t.text()).is_ok()))
                || flow.uncertain(cx, &scopes, body.span)
            {
                continue;
            }
            let at_end = |b: &tx0_ir::Block| {
                matches!(&b.term, Terminator::Return(values) if values.is_empty())
                    && b.term_span.end == body.span.end
            };
            if !body.blocks.iter().any(at_end) {
                continue;
            }
            let constants = tx0_dataflow::constants(body, 200_000);
            if !constants.is_complete() {
                continue;
            }
            let end = body.block_ids().find_map(|id| {
                let b = body.block(id);
                (at_end(b) && constants.is_reachable(id)).then_some(b.term_span)
            });
            if let Some(end) = end {
                found.push((end, name));
            }
        }
        for (span, name) in found {
            let message = format!("`{name}` can reach its end without returning a value");
            flow.emit(cx, span, message, None, "the caller then uses a value that was never returned");
        }
    }
}
