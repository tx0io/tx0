use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::Call;

use super::info;

/// `Assert.ThrowsAsync` and its relatives return a task that fails when the expected
/// exception is not thrown. Without `await`, the test returns at once and passes whatever the
/// code does.
pub(crate) struct UnawaitedThrowsAssertion(RuleInfo);

impl UnawaitedThrowsAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-throws-assertion",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`Assert.ThrowsAsync` is called without `await`, so the test ends before the assertion is checked",
        ))
    }
}

impl Default for UnawaitedThrowsAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedThrowsAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Async"]) {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            let name = call.name.text();
            let assertion = matches!(
                name,
                b"ThrowsAsync"
                    | b"ThrowsAnyAsync"
                    | b"ThrowsExceptionAsync"
                    | b"ThatAsync"
                    | b"RecordExceptionAsync"
            );
            if assertion
                && call
                    .receiver
                    .is_some_and(|r| r.text().ends_with(b"Assert") || r.text().ends_with(b"Record"))
            {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(call.node, format!("`{shown}` is not awaited, so it never fails the test")).emit();
            }
        }
    }
}
