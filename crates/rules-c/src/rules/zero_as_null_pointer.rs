use tx0_c::kind::{ASSIGN_EXPR, BINARY_EXPR, EQ, EQ2, INIT_DECLARATOR, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};
use crate::types::type_of;

/// `char *p = 0;` or `if (q == 0)`: the literal is a null pointer here, which `NULL`
/// says plainly.
pub(crate) struct ZeroAsNullPointer(RuleInfo);

impl ZeroAsNullPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "zero-as-null-pointer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the literal `0` is assigned to or compared with a pointer, where `NULL` says it is a pointer",
        ))
    }
}

impl Default for ZeroAsNullPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZeroAsNullPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let zero = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            literal_token(n).is_some_and(|t| t.text() == b"0")
        };
        let mut found = Vec::new();
        for kind in [ASSIGN_EXPR, BINARY_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if ![EQ, EQ2, NEQ].contains(&op.op()) {
                    continue;
                }
                let (other, literal) = if zero(op.right) {
                    (op.left, op.right)
                } else if zero(op.left) && op.op() != EQ {
                    (op.right, op.left)
                } else {
                    continue;
                };
                if type_of(&scopes, other).is_some_and(|t| t.is_pointer()) && super::as_written(&scopes, expr)
                {
                    found.push(literal);
                }
            }
        }
        for declarator in cx.nodes_of(INIT_DECLARATOR) {
            let Some(value) = declarator.children().last().filter(|v| zero(*v)) else { continue };
            if declarator.child_token(EQ).is_none() {
                continue;
            }
            let Some(name) = declarator.first_child().and_then(crate::syntax::declarator_name) else {
                continue;
            };
            let Some(decl) = scopes.declared(name) else { continue };
            if crate::types::decl_type(&scopes, &decl).is_some_and(|t| t.is_pointer()) {
                found.push(value);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for literal in found {
            cx.report(literal, "`0` stands for a null pointer here; `NULL` says so").emit();
        }
    }
}
