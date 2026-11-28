use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::{info, testing};
use crate::syntax::{Constant, arguments, callee, constant};

/// A fixed wait, such as `cy.wait(1000)` or a promise around `setTimeout`, is either too
/// short on a slow machine, which makes the test flaky, or longer than needed, which makes
/// the suite slow. Waiting for the element, request or state itself is both faster and
/// reliable.
///
/// Reported, inside tests and hooks, are `cy.wait` and `waitForTimeout` with a number,
/// `sleep`, `delay` and `wait` with a number, and `new Promise` whose executor only calls
/// `setTimeout` with a number.
pub(crate) struct TestSleepsFixedTime(RuleInfo);

impl TestSleepsFixedTime {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-sleeps-fixed-time",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a test waits for a fixed time instead of for the condition it needs",
        ))
    }
}

impl Default for TestSleepsFixedTime {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestSleepsFixedTime {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !(text.contains("wait")
            || text.contains("sleep")
            || text.contains("delay")
            || text.contains("setTimeout"))
        {
            return;
        }
        if testing::test_calls(cx).is_empty() {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call) else { continue };
            let args = arguments(call);
            let number =
                args.first().is_some_and(|a| matches!(constant(*a), Some(Constant::Number(n)) if n > 0.0));
            if !number {
                continue;
            }
            let fixed = match target.text() {
                b"cy.wait" => true,
                _ if crate::syntax::callee_name(call) == Some("waitForTimeout") => true,
                b"sleep" | b"delay" | b"wait" => target.kind() == NAME_REF,
                b"setTimeout" => {
                    args.len() == 2
                        && call.ancestors().nth(3).is_some_and(|n| {
                            n.kind() == tx0_ts::kind::NEW_EXPR
                                && callee(n).is_some_and(|c| c.text() == b"Promise")
                        })
                }
                _ => false,
            };
            if fixed && testing::owner(call).is_some() {
                cx.report(call, "this test waits for a fixed time instead of a condition").emit();
            }
        }
    }
}
