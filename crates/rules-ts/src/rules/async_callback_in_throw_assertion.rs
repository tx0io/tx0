use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// An async function never throws when called; its errors reject the promise it returns.
/// `expect(async () => ...).toThrow()` therefore sees no exception and fails, or passes
/// when negated, whatever the code does. `await expect(...).rejects.toThrow()` checks the
/// rejection.
///
/// Reported are `expect` of an async arrow function or function expression followed by
/// `toThrow` or `toThrowError` without `rejects`.
pub(crate) struct AsyncCallbackInThrowAssertion(RuleInfo);

impl AsyncCallbackInThrowAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-callback-in-throw-assertion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`toThrow` is given an async function, whose errors become a rejected promise instead of a throw",
        ))
    }
}

impl Default for AsyncCallbackInThrowAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncCallbackInThrowAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(subject) = found.subject else { continue };
            if !crate::syntax::is_async_function(subject) || found.chain.contains(&"rejects") {
                continue;
            }
            if matches!(found.matcher(), Some("toThrow" | "toThrowError")) {
                cx.report(
                    found.end,
                    "an async function rejects instead of throwing, so `toThrow` never sees the error",
                )
                .emit();
            }
        }
    }
}
