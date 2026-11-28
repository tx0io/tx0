use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.forEach { if (it.bad) return }` leaves the whole function at the first bad item,
/// because `forEach` is inline and an unlabeled `return` belongs to the function. A loop
/// `continue` is written `return@forEach`. A `return` with a value is not reported, since
/// it is plainly meant for the function.
pub(crate) struct ReturnInForEach(RuleInfo);

impl ReturnInForEach {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-from-for-each",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `return` without a label in a `forEach` lambda returns from the enclosing function, not from the lambda",
        ))
    }
}

impl Default for ReturnInForEach {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnInForEach {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(RETURN_EXPR) {
            if node.child_token(AT).is_some() || node.first_child().is_some() {
                continue;
            }
            let Some(lambda) =
                node.ancestors().find(|a| matches!(a.kind(), LAMBDA_EXPR | FUN_DECL | ANON_FUN))
            else {
                continue;
            };
            if lambda.kind() != LAMBDA_EXPR {
                continue;
            }
            let Some(call) = call_of_lambda(lambda) else { continue };
            if !matches!(call.name(), Some("forEach" | "forEachIndexed")) {
                continue;
            }
            cx.report(node, "this `return` leaves the enclosing function, not just this element")
                .note("use `return@forEach` to go on with the next element, or a `for` loop")
                .emit();
        }
    }
}
