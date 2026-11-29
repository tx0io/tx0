use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// By default Spring Security gives a user a new session when they log in, so that a
/// session id planted before the login does not become authenticated. `sessionFixation()
/// .none()` keeps the old session, and with it any id an attacker made the victim use
/// (CWE-384).
///
/// Reported is `none()` called on the result of `sessionFixation()`.
pub(crate) struct SessionFixationOff(RuleInfo);

impl SessionFixationOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "session-fixation-off",
            Tier::Default,
            Level::Error,
            &["security", "cwe-384"],
            "the protection against session fixation is switched off",
        ))
    }
}

impl Default for SessionFixationOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SessionFixationOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["none"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["none"]) {
            let on_fixation =
                call.receiver.and_then(|r| Call::of(unparen(r))).is_some_and(|c| c.named("sessionFixation"));
            if on_fixation {
                found.push((node, "the session id from before the login stays valid after it"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
