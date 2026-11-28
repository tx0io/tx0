use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, LAMBDA_EXPR, METHOD_CALL, NEW_EXPR};

use super::support::calls_named;
use crate::syntax::unparen;

/// `assertThrows(E.class, () -> { prepare(); run(); })` passes if `prepare` throws, which
/// is rarely what was meant. Only the call expected to throw belongs in the lambda.
///
/// Reported is a lambda given to `assertThrows` or `assertThatThrownBy` whose block has
/// more than one statement with a call, or whose expression calls a method on the result
/// of another call or with a call among its arguments.
pub(crate) struct SeveralCallsInThrowsCheck(RuleInfo);

impl SeveralCallsInThrowsCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-calls-in-throws-check",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the code expected to throw in `assertThrows` makes several calls, so the test passes whichever of them throws",
        ))
    }
}

impl Default for SeveralCallsInThrowsCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralCallsInThrowsCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["assertThrows", "assertThatThrownBy", "assertThatExceptionOfType"])
        {
            let Some(lambda) = call.arguments().map(unparen).find(|a| a.kind() == LAMBDA_EXPR) else {
                continue;
            };
            let Some(body) = lambda.children().last() else { continue };
            let several = if body.kind() == BLOCK {
                body.children()
                    .filter(|s| s.descendants().any(|d| d.kind() == METHOD_CALL || d.kind() == NEW_EXPR))
                    .count()
                    > 1
            } else {
                body.descendants().filter(|d| d.kind() == METHOD_CALL || d.kind() == NEW_EXPR).count() > 1
            };
            if several {
                found.push(lambda);
            }
        }
        for lambda in found {
            let Some(arrow) = lambda.child_token(tx0_java::kind::ARROW) else { continue };
            super::facts::report_token(cx, arrow, "several calls here may throw the expected exception");
        }
    }
}
