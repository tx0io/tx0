use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// `cy.pause()`, `page.pause()` and `screen.debug()` stop a test for inspection or print
/// the DOM. Left in, they halt runs in headed mode, flood the log, or make continuous
/// integration wait for input.
///
/// Reported are calls of `cy.pause`, `cy.debug`, `page.pause`, `screen.debug` and
/// `browser.debug`.
pub(crate) struct UiTestDebugCall(RuleInfo);

impl UiTestDebugCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "ui-test-debug-call",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a UI test pauses or dumps state with a debugging call left in it",
        ))
    }
}

impl Default for UiTestDebugCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UiTestDebugCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("pause") && !text.contains("debug") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let name = match target.text() {
                b"cy.pause" | b"cy.debug" | b"page.pause" | b"screen.debug" | b"browser.debug" => {
                    String::from_utf8_lossy(target.text()).into_owned()
                }
                _ => continue,
            };
            cx.report(call, format!("`{name}` is a debugging call left in the test")).emit();
        }
    }
}
