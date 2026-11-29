use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// `target.postMessage(data, "*")` delivers the data to whatever page the target window
/// shows at that moment. If the window was navigated elsewhere, or opened by an attacker,
/// a foreign origin receives it. Naming the expected origin makes the browser drop the
/// message otherwise.
///
/// Reported are calls of a method `postMessage` whose second argument is the literal
/// `"*"`; for workers and message ports the second argument is a list of transferables,
/// never a string.
pub(crate) struct PostMessageAnyOrigin(RuleInfo);

impl PostMessageAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "post-message-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-345"],
            "`postMessage` sends data to whatever origin the target window has, with `\"*\"`",
        ))
    }
}

impl Default for PostMessageAnyOrigin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PostMessageAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["postMessage"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["postMessage"]) {
            let args = calls::args(call);
            let Some(origin) = args.get(1).copied() else { continue };
            if calls::string(origin).as_deref() == Some("*") {
                cx.report(origin, "`\"*\"` lets any origin receive this message; name the expected origin")
                    .emit();
            }
        }
    }
}
