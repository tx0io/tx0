use tx0_c::kind::{
    BOOL_KW, CHAR_KW, DOUBLE_KW, ENUM_SPEC, FLOAT_KW, INT_KW, LONG_KW, SHORT_KW, SIGNED_KW, SPECIFIERS,
    STRUCT_SPEC, UNION_SPEC, UNSIGNED_KW, VOID_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::{Span, Terminator};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::flow::Flow;
use crate::syntax::DECLARATORS;
use crate::types::{Derived, derivations};

/// A function declared to return a value in which some path reaches the closing brace:
/// the caller then reads a value that was never returned, which is undefined.
///
/// ```c
/// int sign(int x)
/// {
///     if (x > 0)
///         return 1;
///     if (x < 0)
///         return -1;
/// }   // sign(0) returns nothing
/// ```
///
/// The rule follows each function through the shared IR, so a path that ends in a call
/// that does not return, such as `exit` or `abort`, or in a function declared
/// `_Noreturn` or `__attribute__((noreturn))` in the file or, with the translation-unit
/// view, in its headers, does not count, nor does a path that the conditions on it rule
/// out. Only return types written with keywords, or with a pointer, are known to have a
/// value; a type name of a header might stand for `void`. `main` returns 0 at its end. In
/// the file as written, a function that calls something neither the file nor the C
/// library declares is left alone, since it may be a macro that returns or a function that
/// does not.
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

/// Whether a function definition certainly returns a value.
fn returns_value(def: SyntaxNode<'_>) -> bool {
    let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { return false };
    let Some(derived) = derivations(declarator) else { return false };
    match derived.as_slice() {
        [Derived::Function] => {}
        [Derived::Function, Derived::Pointer { .. }, ..] => return true,
        _ => return false,
    }
    let Some(specifiers) = def.child(SPECIFIERS) else { return false };
    let keyword = specifiers.child_tokens().any(|t| {
        [INT_KW, CHAR_KW, LONG_KW, SHORT_KW, SIGNED_KW, UNSIGNED_KW, FLOAT_KW, DOUBLE_KW, BOOL_KW]
            .contains(&t.kind())
    });
    let record = specifiers.children().any(|c| [STRUCT_SPEC, UNION_SPEC, ENUM_SPEC].contains(&c.kind()));
    let named = specifiers
        .children()
        .any(|c| c.kind() == tx0_c::kind::TYPEDEF_NAME || c.kind() == tx0_c::kind::MACRO_SPECIFIER);
    (keyword || record) && !named && specifiers.child_token(VOID_KW).is_none()
}

impl Rule for MissingReturnValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        let mut found: Vec<(Span, String)> = Vec::new();
        for (node, body) in flow.lowered_bodies() {
            let name = &*body.func.path;
            if name == "main" || name.contains('.') {
                continue;
            }
            let def = flow.tree(cx).node(node);
            if !returns_value(def) || flow.uncertain(cx, &scopes, body.span) {
                continue;
            }
            let falls_off = body.blocks.iter().any(|b| {
                matches!(&b.term, Terminator::Return(values) if values.is_empty())
                    && b.term_span.end == body.span.end
            });
            if !falls_off {
                continue;
            }
            let constants = tx0_dataflow::constants(body, 200_000);
            if !constants.is_complete() {
                continue;
            }
            let end = body.block_ids().find_map(|id| {
                let b = body.block(id);
                let at_end = matches!(&b.term, Terminator::Return(values) if values.is_empty())
                    && b.term_span.end == body.span.end;
                (at_end && constants.is_reachable(id)).then_some(b.term_span)
            });
            if let Some(end) = end {
                found.push((end, name.to_owned()));
            }
        }
        for (span, name) in found {
            let message = format!("`{name}` can reach its end without returning a value");
            flow.emit(cx, span, message, None, "the caller then reads a value that was never returned");
        }
    }
}
