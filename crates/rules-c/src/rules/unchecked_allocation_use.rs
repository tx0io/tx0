use tx0_c::kind::{ASSIGN_EXPR, DECLARATION, EQ, EXPR_STMT, INIT_DECLARATOR, RETURN_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, branches, dereference, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// `p = malloc(n); p->len = 0;`: `malloc` returns NULL when memory runs out, and the next
/// statement writes through the result without looking, which crashes or, at an offset,
/// writes to memory near address zero.
///
/// The allocation must be assigned to a local variable or parameter, or initialize one,
/// and the very next statement must dereference it or pass it as the destination of
/// `memset`, `memcpy`, `strcpy` or `sprintf`, in a part that always runs.
pub(crate) struct UncheckedAllocationUse(RuleInfo);

impl UncheckedAllocationUse {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-allocation-use",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-690"],
            "memory from `malloc` is used right away without a test that the allocation succeeded",
        ))
    }
}

impl Default for UncheckedAllocationUse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedAllocationUse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "calloc", "realloc", "strdup"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"malloc", b"calloc", b"realloc", b"strdup"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some((stmt, decl)) = allocated(&scopes, call.node) else { continue };
            let Some(next) = stmt.next_sibling() else { continue };
            if ![EXPR_STMT, DECLARATION, RETURN_STMT].contains(&next.kind()) || branches(next) {
                continue;
            }
            let Some(place) = dereference(&scopes, next, decl).or_else(|| destination(&scopes, next, decl))
            else {
                continue;
            };
            if !as_written(&scopes, call.node) || !as_written(&scopes, next) {
                continue;
            }
            let name = name_of(decl.name);
            let function = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(place, format!("`{name}` is used without a test that `{function}` succeeded"))
                .label(call.node, "may return NULL")
                .emit();
        }
    }
}

/// The statement that stores an allocation in a local variable or parameter, and the
/// variable: `p = malloc(n);` or `T *p = malloc(n);`.
fn allocated<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'a>) -> Option<(SyntaxNode<'a>, Decl<'a>)> {
    let mut node = call;
    let mut parent = node.parent()?;
    while parent.kind() == tx0_c::kind::CAST_EXPR || parent.kind() == tx0_c::kind::PAREN_EXPR {
        node = parent;
        parent = node.parent()?;
    }
    let (stmt, decl) = if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let stmt = parent.parent().filter(|s| s.kind() == EXPR_STMT)?;
        (stmt, scopes.decl_of(parent.first_child()?)?)
    } else if parent.kind() == INIT_DECLARATOR {
        let stmt = parent.parent().filter(|s| s.kind() == DECLARATION)?;
        let name = crate::syntax::declarator_name(parent.first_child()?)?;
        let next = stmt.next_sibling()?;
        let decl = next
            .descendants()
            .filter(|n| n.kind() == tx0_c::kind::NAME_REF && n.text() == name.text())
            .find_map(|n| scopes.decl_of(n).filter(|d| d.node == parent))?;
        (stmt, decl)
    } else {
        return None;
    };
    (matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) && decl.certain()).then_some((stmt, decl))
}

/// The variable as the destination of a function that writes to it.
fn destination<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, decl: Decl<'_>) -> Option<SyntaxNode<'a>> {
    let names: [&[u8]; 6] = [b"memset", b"memcpy", b"memmove", b"strcpy", b"strcat", b"sprintf"];
    stmt.descendants().filter_map(Call::of).find_map(|call| {
        if !names.contains(&call.name()) || !library_function(scopes, call.name()) {
            return None;
        }
        let first = call.arguments()?.first().copied()?;
        refers_to(scopes, unparen(first), decl).then_some(first)
    })
}
