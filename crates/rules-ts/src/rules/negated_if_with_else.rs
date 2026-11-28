use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BANG, ELSE_KW, IF_STMT, PREFIX_EXPR};

use super::info;
use crate::syntax::{operation, unparen};

/// `if (!ready) { a(); } else { b(); }` makes the reader undo the negation to see when
/// `b` runs. Swapping the branches and dropping the `!` says the same plainly.
///
/// The condition must be a negation with `!`, or a comparison with `!==` or `!=`, and the
/// statement must have an `else` branch that is not another `if`, so that swapping does
/// not break up a chain.
pub(crate) struct NegatedIfWithElse(RuleInfo);

impl NegatedIfWithElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-if-with-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if statement with an else branch tests a negated condition",
        ))
    }
}

impl Default for NegatedIfWithElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedIfWithElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(IF_STMT) {
            if statement.child_token(ELSE_KW).is_none() {
                continue;
            }
            let parts: Vec<_> = statement.children().collect();
            let [condition, _, otherwise] = parts.as_slice() else { continue };
            if otherwise.kind() == IF_STMT {
                continue;
            }
            let condition = unparen(*condition);
            let negated = if condition.kind() == PREFIX_EXPR {
                condition.first_token().is_some_and(|t| t.kind() == BANG)
            } else {
                operation(condition).is_some_and(|op| op.operator == "!==" || op.operator == "!=")
            };
            if negated {
                cx.report(
                    condition,
                    "this condition is negated although the `if` has an `else`; swap the branches",
                )
                .emit();
            }
        }
    }
}
