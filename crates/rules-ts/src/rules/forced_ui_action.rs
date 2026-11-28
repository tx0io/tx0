use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::calls;
use super::info;
use crate::syntax::{Constant, constant};

/// Cypress and Playwright wait until an element is visible, enabled and not covered before
/// they click or type. `force: true` skips those checks, so a test can pass by clicking a
/// hidden or covered element that no user could reach.
///
/// Reported are calls of `click`, `dblclick`, `rightclick`, `check`, `uncheck`, `type`,
/// `clear`, `select`, `selectOption`, `fill`, `hover`, `tap`, `trigger`, `press`,
/// `setChecked` and `dragTo` with an options object that sets `force` to `true`.
pub(crate) struct ForcedUiAction(RuleInfo);

impl ForcedUiAction {
    pub(crate) fn new() -> Self {
        Self(info(
            "forced-ui-action",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a UI test forces an action with `{ force: true }`, skipping the checks that the element can be used",
        ))
    }
}

impl Default for ForcedUiAction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForcedUiAction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("force") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = crate::syntax::callee_name(call) else { continue };
            if !matches!(
                name,
                "click"
                    | "dblclick"
                    | "rightclick"
                    | "check"
                    | "uncheck"
                    | "type"
                    | "clear"
                    | "select"
                    | "selectOption"
                    | "fill"
                    | "hover"
                    | "tap"
                    | "trigger"
                    | "press"
                    | "setChecked"
                    | "dragTo"
            ) {
                continue;
            }
            let forced = calls::args(call).iter().any(|a| {
                calls::property(*a, "force").is_some_and(|v| constant(v) == Some(Constant::Bool(true)))
            });
            if forced {
                cx.report(call, format!("`{name}` is forced and skips the checks that a user could do this"))
                    .emit();
            }
        }
    }
}
