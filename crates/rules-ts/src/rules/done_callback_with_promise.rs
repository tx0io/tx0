use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NAME, PARAM, PARAM_LIST};

use super::{info, testing};

/// A test ends either when it calls `done` or when its promise settles. An async test with
/// a `done` parameter does both; Mocha fails it as overspecified and Jest rejects it, and
/// an error after the promise settles is lost.
///
/// Reported are async callbacks of tests and hooks whose first parameter is named `done`,
/// `cb`, `callback`, `next` or `finish`.
pub(crate) struct DoneCallbackWithPromise(RuleInfo);

impl DoneCallbackWithPromise {
    pub(crate) fn new() -> Self {
        Self(info(
            "done-callback-with-promise",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test both takes a `done` callback and is async, two ways to signal its end",
        ))
    }
}

impl Default for DoneCallbackWithPromise {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoneCallbackWithPromise {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.role == testing::Role::Suite || found.table.is_some() || found.has("each") {
                continue;
            }
            let Some(callback) = found.callback().filter(|f| crate::syntax::is_async_function(*f)) else {
                continue;
            };
            let Some(name) = callback
                .child(PARAM_LIST)
                .and_then(|l| l.children().find(|p| p.kind() == PARAM))
                .and_then(|p| p.child(NAME))
            else {
                continue;
            };
            if matches!(name.text(), b"done" | b"cb" | b"callback" | b"next" | b"finish") {
                cx.report(name, "this test takes a completion callback and is async as well").emit();
            }
        }
    }
}
