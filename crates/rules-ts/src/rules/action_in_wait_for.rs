use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// `waitFor` calls its callback again and again until it stops throwing. An event fired in
/// it is fired on every attempt, so the test clicks or types more often than it says.
/// Actions belong before `waitFor`, and only the check inside.
///
/// Reported are calls of `fireEvent` and user event methods inside the callback of
/// `waitFor`.
pub(crate) struct ActionInWaitFor(RuleInfo);

impl ActionInWaitFor {
    pub(crate) fn new() -> Self {
        Self(info(
            "action-in-wait-for",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a callback of `waitFor` fires events, which it repeats every time it retries",
        ))
    }
}

impl Default for ActionInWaitFor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ActionInWaitFor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("waitFor") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_none_or(|c| c.text() != b"waitFor") {
                continue;
            }
            let Some(callback) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            for inner in callback.descendants().filter(|n| n.kind() == CALL_EXPR) {
                let Some(target) = callee(inner) else { continue };
                let text = target.text();
                if text.starts_with(b"fireEvent")
                    || text.starts_with(b"userEvent.")
                    || text.starts_with(b"user.")
                {
                    cx.report(inner, "this event is fired again every time `waitFor` retries").emit();
                }
            }
        }
    }
}
