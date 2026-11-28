use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// Spring Security hides `UsernameNotFoundException` behind a generic bad-credentials error
/// so that a login form does not confirm which names exist. `setHideUserNotFoundExceptions(false)`
/// turns that off.
pub(crate) struct UserNotFoundRevealed(RuleInfo);

impl UserNotFoundRevealed {
    pub(crate) fn new() -> Self {
        Self(info(
            "user-not-found-revealed",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-204"],
            "an authentication provider reports unknown user names differently from wrong passwords, which lets anyone find out which accounts exist",
        ))
    }
}

impl Default for UserNotFoundRevealed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UserNotFoundRevealed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setHideUserNotFoundExceptions"]) {
            if call.arguments().next().is_some_and(|a| a.text() == b"false") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "unknown user names become distinguishable from wrong passwords").emit();
        }
    }
}
