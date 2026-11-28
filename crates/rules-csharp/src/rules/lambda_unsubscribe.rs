use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ANONYMOUS_METHOD, ASSIGN_EXPR, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{operation, unparen};

/// `button.Click -= (s, e) => Save();` creates a new delegate that was never subscribed, so
/// nothing is removed and the handler added earlier stays. Keep the delegate in a variable or
/// use a method, and remove that.
pub(crate) struct LambdaUnsubscribe(RuleInfo);

impl LambdaUnsubscribe {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-unsubscribe",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a lambda or anonymous method is removed from an event, which removes nothing",
        ))
    }
}

impl Default for LambdaUnsubscribe {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaUnsubscribe {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "-=" {
                continue;
            }
            let right = unparen(op.right);
            if right.kind() == LAMBDA_EXPR || right.kind() == ANONYMOUS_METHOD {
                cx.report(right, "removing a new lambda from an event removes nothing")
                    .note("remove the delegate that was added, kept in a variable or written as a method")
                    .emit();
            }
        }
    }
}
