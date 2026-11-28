use tx0_c::kind::{BINARY_EXPR, INDEX_EXPR, PREFIX_EXPR, SIZEOF_EXPR, SLASH, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{array_length, char_array};
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};

/// `buf[sizeof buf] = '\0';`: the valid indexes run up to the size minus one, so this
/// writes one past the end, usually where `sizeof buf - 1` was meant.
///
/// The array must be declared with a length in the file, and the index must be `sizeof`
/// of it, for an array of a character type, or `sizeof a / sizeof a[0]` or
/// `sizeof a / sizeof *a`.
pub(crate) struct IndexAtArraySize(RuleInfo);

impl IndexAtArraySize {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-at-array-size",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-193"],
            "an array is indexed with its own size or element count, one past its last element",
        ))
    }
}

impl Default for IndexAtArraySize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAtArraySize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(INDEX_EXPR).collect();
        for index_expr in found {
            let (Some(array), Some(index)) = (index_expr.first_child(), index_expr.children().nth(1)) else {
                continue;
            };
            let Some(decl) = scopes
                .decl_of(array)
                .filter(|d| d.is_object() && d.kind != crate::scope::DeclKind::Parameter)
            else {
                continue;
            };
            if array_length(&decl).is_none() {
                continue;
            }
            let index = unparen(index);
            let whole = sizeof_of(&scopes, index) == Some(decl) && char_array(&decl);
            let count = index.kind() == BINARY_EXPR
                && operation(index).is_some_and(|o| {
                    o.op() == SLASH
                        && sizeof_of(&scopes, o.left) == Some(decl)
                        && element_sizeof(&scopes, o.right) == Some(decl)
                });
            if !(whole || count) || !as_written(&scopes, index_expr) {
                continue;
            }
            let name = crate::facts::name_of(decl.name);
            cx.report(index_expr, format!("this index is the length of `{name}`, one past its last element"))
                .emit();
        }
    }
}

/// The variable `sizeof x` or `sizeof(x)` measures.
fn sizeof_of<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let expr = unparen(expr);
    if expr.kind() != SIZEOF_EXPR {
        return None;
    }
    scopes.decl_of(expr.first_child()?)
}

/// The array `sizeof a[0]` or `sizeof *a` measures an element of.
fn element_sizeof<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let expr = unparen(expr);
    if expr.kind() != SIZEOF_EXPR {
        return None;
    }
    let inner = unparen(expr.first_child()?);
    if inner.kind() == INDEX_EXPR {
        return scopes.decl_of(inner.first_child()?);
    }
    if inner.kind() == PREFIX_EXPR && inner.first_token().is_some_and(|t| t.kind() == STAR) {
        return scopes.decl_of(inner.first_child()?);
    }
    None
}
