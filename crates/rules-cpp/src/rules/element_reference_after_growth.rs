use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    AMP, ASSIGN_EXPR, CALL_EXPR, COMPOUND_STMT, DECLARATION, EQ, EXPR_STMT, INDEX_EXPR, INIT_DECLARATOR,
    LAMBDA_EXPR, NAME_REF, POINTER_DECLARATOR, PREFIX_EXPR, REFERENCE_DECLARATOR, STAR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::{MemberCall, by_value, std_template, std_type};
use crate::facts::refers_to;
use crate::scope::{Decl, Scopes};
use crate::syntax::unparen;

/// `int &first = v[0]; v.push_back(x); use(first);`: a reference, pointer or iterator to an
/// element of a `std::vector` or `std::string` is invalidated when the container grows past
/// its capacity, is cleared or is resized, since the elements may move to new storage.
/// Reading through it afterwards is undefined.
///
/// ```cpp
/// std::vector<Item> items = load();
/// Item &last = items.back();
/// items.push_back(Item{});   // may move every element
/// last.count++;              // writes to freed memory
/// ```
///
/// The rule looks at one block at a time: a reference or pointer declared from an element
/// (`v[i]`, `v.at(i)`, `v.front()`, `v.back()`, `&v[i]`, `v.data()`) or an iterator from
/// `v.begin()` or `v.end()`, then a statement of the same block that calls `push_back`,
/// `emplace_back`, `insert`, `emplace`, `resize`, `reserve`, `assign`, `clear` or
/// `shrink_to_fit` on the container, then a use of the variable later in the block. The
/// container must be a local or parameter declared in the file as a `std::vector` or
/// `std::string` object. A container on which `reserve` is called before the reference is
/// taken is left alone, since its growth may stay within the capacity.
pub(crate) struct ElementReferenceAfterGrowth(RuleInfo);

impl ElementReferenceAfterGrowth {
    pub(crate) fn new() -> Self {
        Self(info(
            "element-reference-after-growth",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-416"],
            "a reference, pointer or iterator into a vector or string is used after the container may have reallocated",
        ))
    }
}

impl Default for ElementReferenceAfterGrowth {
    fn default() -> Self {
        Self::new()
    }
}

/// The member functions that may move the elements of a vector or string.
const GROWING: &[&[u8]] = &[
    b"push_back",
    b"emplace_back",
    b"insert",
    b"emplace",
    b"resize",
    b"reserve",
    b"assign",
    b"clear",
    b"shrink_to_fit",
    b"append",
];

/// The member functions that give a reference into the container.
const ELEMENT: &[&[u8]] = &[b"at", b"front", b"back"];

/// The member functions that give a pointer or iterator into the container.
const POSITION: &[&[u8]] = &[b"data", b"begin", b"end", b"cbegin", b"cend", b"rbegin", b"rend"];

impl Rule for ElementReferenceAfterGrowth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !GROWING.iter().any(|g| crate::cxx::contains(cx.text(), g)) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, String, String, &[u8])> = Vec::new();
        for block in cx.nodes_of(COMPOUND_STMT) {
            let statements: Vec<_> = block.children().collect();
            for (i, statement) in statements.iter().enumerate() {
                if statement.kind() != DECLARATION {
                    continue;
                }
                for init in statement.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                    let Some((variable, container)) = into_container(cx, &scopes, init) else { continue };
                    let is_variable = |n: SyntaxNode<'_>| {
                        n.kind() == NAME_REF && scopes.decl_of(n).is_some_and(|d| d.node == init)
                    };
                    if reserved_before(&scopes, block, init, container) {
                        continue;
                    }
                    let Some((at, method)) = statements[i + 1..]
                        .iter()
                        .enumerate()
                        .find_map(|(j, s)| growth(&scopes, *s, container).map(|m| (i + 1 + j, m)))
                    else {
                        continue;
                    };
                    // Pointers and iterators may be set again before the use.
                    let mut used = None;
                    for later in &statements[at + 1..] {
                        if assigns(*later, is_variable) {
                            break;
                        }
                        if let Some(name) =
                            later.descendants().find(|n| is_variable(*n) && !in_lambda(*n, *later))
                        {
                            used = Some(name);
                            break;
                        }
                    }
                    let Some(used) = used else { continue };
                    if !as_written(&scopes, statements[at]) || !as_written(&scopes, init) {
                        continue;
                    }
                    found.push((used, variable, crate::facts::name_of(container.name), method));
                }
            }
        }
        for (node, variable, container, method) in found {
            let method = String::from_utf8_lossy(method);
            cx.report(
                node,
                format!("`{variable}` points into `{container}`, which `{method}` may have reallocated"),
            )
            .note("take the reference again after the change, or keep an index instead")
            .emit();
        }
    }
}

/// The variable a declarator declares and the container it points into, if the declarator
/// is a reference or pointer to an element, or an iterator, of a vector or string.
fn into_container<'a>(
    cx: &Context<'_>,
    scopes: &Scopes<'a>,
    init: SyntaxNode<'_>,
) -> Option<(String, Decl<'a>)> {
    init.child_token(EQ)?;
    let declarator = init.first_child()?;
    let value = unparen(init.children().last()?);
    let reference = declarator.kind() == REFERENCE_DECLARATOR;
    let pointer = declarator.kind() == POINTER_DECLARATOR;
    let object = match value.kind() {
        // `v[i]`
        k if k == INDEX_EXPR && reference => value.first_child()?,
        // `&v[i]`, `&v.back()`
        k if k == PREFIX_EXPR && pointer && value.child_token(AMP).is_some() => {
            let inner = unparen(value.first_child()?);
            match inner.kind() {
                k if k == INDEX_EXPR => inner.first_child()?,
                k if k == CALL_EXPR => {
                    let call = MemberCall::of(inner).filter(|c| ELEMENT.contains(&c.name))?;
                    call.object
                }
                _ => return None,
            }
        }
        // `*v.begin()`
        k if k == PREFIX_EXPR && reference && value.child_token(STAR).is_some() => {
            let call =
                MemberCall::of(unparen(value.first_child()?)).filter(|c| POSITION.contains(&c.name))?;
            call.object
        }
        k if k == CALL_EXPR => {
            let call = MemberCall::of(value)?;
            let gives = if reference { ELEMENT } else { POSITION };
            if !gives.contains(&call.name) {
                return None;
            }
            call.object
        }
        _ => return None,
    };
    let object = unparen(object);
    if object.kind() != NAME_REF {
        return None;
    }
    let container = scopes.decl_of(object)?;
    let specifiers = container.specifiers?;
    let vector = std_template(cx, specifiers, &["vector"]).is_some()
        || std_type(cx, Some(specifiers), &["string", "wstring", "u16string", "u32string"]).is_some();
    if !vector || !by_value(&container) || !container.certain() {
        return None;
    }
    let name = crate::syntax::declarator_name(declarator)?;
    Some((crate::facts::name_of(name), container))
}

/// The growing member function a statement of the block calls on the container, outside
/// any condition: the statement is a call `v.push_back(...)` itself.
fn growth(scopes: &Scopes<'_>, statement: SyntaxNode<'_>, container: Decl<'_>) -> Option<&'static [u8]> {
    if statement.kind() != EXPR_STMT {
        return None;
    }
    let call = MemberCall::of(unparen(statement.first_child()?))?;
    let method = GROWING.iter().find(|g| **g == call.name)?;
    refers_to(scopes, unparen(call.object), container).then_some(*method)
}

/// Whether `reserve` is called on the container in the block before the declaration.
fn reserved_before(
    scopes: &Scopes<'_>,
    block: SyntaxNode<'_>,
    init: SyntaxNode<'_>,
    container: Decl<'_>,
) -> bool {
    let start = init.text_range().start;
    block.descendants().take_while(|n| n.text_range().start < start).any(|n| {
        MemberCall::of(n)
            .is_some_and(|c| c.name == b"reserve" && refers_to(scopes, unparen(c.object), container))
    })
}

/// Whether a statement assigns the variable a new value.
fn assigns(statement: SyntaxNode<'_>, is_variable: impl Fn(SyntaxNode<'_>) -> bool) -> bool {
    std::iter::once(statement)
        .chain(statement.descendants())
        .any(|n| n.kind() == ASSIGN_EXPR && n.first_child().map(unparen).is_some_and(&is_variable))
}

/// Whether a node is inside a lambda within the statement, which may run later.
fn in_lambda(node: SyntaxNode<'_>, statement: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| *a != statement).any(|a| a.kind() == LAMBDA_EXPR)
}
