use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// Test frameworks call the callback of `describe` synchronously to collect its tests. An
/// async callback returns at its first `await`, and tests registered after it are lost or
/// attached to another suite. Jest and Vitest reject such callbacks.
///
/// Reported are async functions given to `describe`, `context` or `suite`.
pub(crate) struct AsyncDescribeCallback(RuleInfo);

impl AsyncDescribeCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-describe-callback",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a suite callback is async, but suites are collected synchronously",
        ))
    }
}

impl Default for AsyncDescribeCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncDescribeCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Suite {
                continue;
            }
            let Some(callback) = found.callback().filter(|f| crate::syntax::is_async_function(*f)) else {
                continue;
            };
            let Some(keyword) = callback.child_token(tx0_ts::kind::ASYNC_KW) else { continue };
            cx.report_span(
                crate::syntax::token_span(keyword),
                crate::symbol(found.call),
                "this suite callback is async, but suites are collected synchronously",
            )
            .emit();
        }
    }
}
