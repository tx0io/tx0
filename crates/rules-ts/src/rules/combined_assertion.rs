use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::{info, testing};
use crate::syntax::{Constant, arguments, constant, operation};

/// `expect(a && b).toBe(true)` or `assert(a && b)` fails with "expected true, received
/// false" and leaves open which part failed. One assertion per condition reports the one
/// that did.
///
/// Reported are `expect` of an `&&` expression followed by `toBe(true)` or `toBeTruthy()`,
/// and `assert` or `assert.ok` of an `&&` expression.
pub(crate) struct CombinedAssertion(RuleInfo);

impl CombinedAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "combined-assertion",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "one assertion checks several conditions joined with `&&`, so a failure does not say which one",
        ))
    }
}

impl Default for CombinedAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CombinedAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(subject) = found.subject else { continue };
            if operation(subject).is_none_or(|o| o.operator != "&&") {
                continue;
            }
            let args = found.matcher_args();
            let truthy = match (found.matcher(), args.as_slice()) {
                (Some("toBe" | "toEqual"), [a]) => constant(*a) == Some(Constant::Bool(true)),
                (Some("toBeTruthy"), []) => true,
                _ => false,
            };
            if truthy && !found.negated() {
                cx.report(found.end, "this assertion joins several conditions; a failure will not say which")
                    .emit();
            }
        }
        if !cx.text().contains("assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let assert =
                (target.kind() == NAME_REF && target.text() == b"assert") || target.text() == b"assert.ok";
            if assert
                && arguments(call).first().and_then(|a| operation(*a)).is_some_and(|o| o.operator == "&&")
            {
                cx.report(call, "this assertion joins several conditions; a failure will not say which")
                    .emit();
            }
        }
    }
}
