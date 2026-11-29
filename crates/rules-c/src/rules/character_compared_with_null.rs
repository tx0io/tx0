use tx0_c::kind::{BINARY_EXPR, EQ2, NAME_REF, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `if (*s == NULL)` or `while (buf[i] != NULL)`: a character is compared with the null
/// pointer constant where the null character `'\0'` was meant. It works where `NULL` is
/// `0` and fails to compile or warns where it is `((void *)0)`.
///
/// The other operand must be a character, as the file declares it, and `NULL` the C
/// library's. The fix writes `'\0'`.
pub(crate) struct CharacterComparedWithNull(RuleInfo);

impl CharacterComparedWithNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "character-compared-with-null",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character is compared with `NULL` where the null character was meant",
        ))
    }
}

impl Default for CharacterComparedWithNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharacterComparedWithNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"NULL") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let null = |n| {
                let n = unparen(n);
                n.kind() == NAME_REF && n.text() == b"NULL"
            };
            let (value, null_node) = if null(op.right) {
                (op.left, op.right)
            } else if null(op.left) {
                (op.right, op.left)
            } else {
                continue;
            };
            let character = type_of(&scopes, value).is_some_and(|t| {
                t.derived.is_empty() && matches!(t.base, Base::Char) && !value_is_literal(value)
            });
            if !character || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(
                expr,
                "a character is compared with `NULL`, the null pointer, not with the null character",
            )
            .fix(Applicability::Safe, "compare with '\\0'", vec![replace(unparen(null_node), "'\\0'")])
            .emit();
        }
    }
}

fn value_is_literal(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    unparen(node).kind() == tx0_c::kind::LITERAL
}
