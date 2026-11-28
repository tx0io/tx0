use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CALL_EXPR, EXPR_STMT, NAME, PARAM, PARAM_LIST};

use super::{info, testing};
use crate::syntax::{callee, unparen};

/// Calling `done` ends an asynchronous test. Statements after it run once the framework
/// has moved on, so their failures are reported against another test, or not at all.
///
/// Reported are statements that follow a `done()` call in the same block of a test or hook
/// whose callback takes a parameter named `done`.
pub(crate) struct CodeAfterDone(RuleInfo);

impl CodeAfterDone {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-after-done",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test runs code after calling `done`, which may run after the test is over",
        ))
    }
}

impl Default for CodeAfterDone {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CodeAfterDone {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("done") {
            return;
        }
        for found in testing::test_calls(cx) {
            let Some(callback) = found.callback() else { continue };
            let done = callback
                .child(PARAM_LIST)
                .and_then(|l| l.children().find(|p| p.kind() == PARAM))
                .and_then(|p| p.child(NAME))
                .is_some_and(|n| n.text() == b"done");
            if !done {
                continue;
            }
            for block in std::iter::once(callback).chain(callback.descendants()).filter(|b| b.kind() == BLOCK)
            {
                if crate::syntax::in_nested_function(block, callback) {
                    continue;
                }
                let statements: Vec<_> = block.children().collect();
                let call_done = statements.iter().position(|s| {
                    s.kind() == EXPR_STMT
                        && s.first_child().map(unparen).is_some_and(|c| {
                            c.kind() == CALL_EXPR && callee(c).is_some_and(|t| t.text() == b"done")
                        })
                });
                if let Some(next) = call_done.and_then(|i| statements.get(i + 1))
                    && next.kind() != tx0_ts::kind::RETURN_STMT
                {
                    cx.report(*next, "this runs after `done()` has ended the test").emit();
                }
            }
        }
    }
}
