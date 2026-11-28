use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// Jest and Vitest move `mock` calls above the imports of the file so that modules load
/// the mock. Inside a test or hook, the call is hoisted only within that function, after
/// the real module has been imported, so the mock does not apply to it.
///
/// Reported are calls of `jest.mock` and `vi.mock` inside the callback of a test or hook.
pub(crate) struct MockCallNotAtTopLevel(RuleInfo);

impl MockCallNotAtTopLevel {
    pub(crate) fn new() -> Self {
        Self(info(
            "mock-call-not-at-top-level",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`jest.mock` or `vi.mock` is called inside a function, where its hoisting does not reach the imports",
        ))
    }
}

impl Default for MockCallNotAtTopLevel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MockCallNotAtTopLevel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".mock(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(target.text(), b"jest.mock" | b"vi.mock") {
                continue;
            }
            if super::testing::owner(call).is_some_and(|(owner, _)| owner.role != super::testing::Role::Suite)
            {
                cx.report(call, "this mock is inside a function, so it is not hoisted above the imports")
                    .emit();
            }
        }
    }
}
