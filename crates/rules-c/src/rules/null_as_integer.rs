use tx0_c::kind::{ASSIGN_EXPR, BINARY_EXPR, EQ, EQ2, INIT_DECLARATOR, NAME_REF, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `int count = NULL;` or `if (n == NULL)`: `NULL` is a null pointer constant, and where
/// it is defined as `((void *)0)` the code does not compile or converts a pointer to an
/// integer. `0` is the integer meant.
///
/// The other side must be a variable declared with an integer type in the file, and
/// `NULL` must not be defined in the file.
pub(crate) struct NullAsInteger(RuleInfo);

impl NullAsInteger {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-as-integer",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`NULL` is assigned to, compared with or returned as an integer rather than a pointer",
        ))
    }
}

impl Default for NullAsInteger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullAsInteger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"NULL") || !cx.text().contains("NULL") {
            return;
        }
        let is_null = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            n.kind() == NAME_REF && n.text() == b"NULL"
        };
        let integer = |t: &crate::types::Type<'_>| {
            t.derived.is_empty() && matches!(t.base, Base::Signed | Base::Unsigned | Base::Enum)
        };
        let mut found = Vec::new();
        for kind in [ASSIGN_EXPR, BINARY_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if ![EQ, EQ2, NEQ].contains(&op.op()) {
                    continue;
                }
                let (other, null) = if is_null(op.right) {
                    (op.left, op.right)
                } else if is_null(op.left) && op.op() != EQ {
                    (op.right, op.left)
                } else {
                    continue;
                };
                if type_of(&scopes, other).is_some_and(|t| integer(&t)) && super::as_written(&scopes, expr) {
                    found.push(null);
                }
            }
        }
        for declarator in cx.nodes_of(INIT_DECLARATOR) {
            let Some(value) = declarator.children().last().filter(|v| is_null(*v)) else { continue };
            if declarator.child_token(EQ).is_none() {
                continue;
            }
            let Some(name) = declarator.first_child().and_then(crate::syntax::declarator_name) else {
                continue;
            };
            let Some(decl) = scopes.declared(name) else { continue };
            if crate::types::decl_type(&scopes, &decl).is_some_and(|t| integer(&t)) {
                found.push(value);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for null in found {
            cx.report(null, "`NULL` is a pointer constant but stands for an integer here").emit();
        }
    }
}
