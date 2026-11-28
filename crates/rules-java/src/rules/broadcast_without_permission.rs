use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, NULL_KW};

use super::support::calls_named;
use super::test_code::imports_from;
use crate::syntax::unparen;

/// `sendBroadcast(intent)` delivers the intent to every app that registered for its
/// action. Data in it reaches apps the sender never meant to inform; a receiver permission,
/// or an explicit package, limits who gets it.
///
/// Reported, in files that import `android`, is `sendBroadcast` with one argument,
/// `sendBroadcastAsUser` with two and `sendOrderedBroadcast` with one, or with `null` as
/// the permission.
pub(crate) struct BroadcastWithoutPermission(RuleInfo);

impl BroadcastWithoutPermission {
    pub(crate) fn new() -> Self {
        Self(info(
            "broadcast-to-any-app",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-927"],
            "an Android broadcast is sent without naming a permission receivers must hold, so any app can receive it",
        ))
    }
}

impl Default for BroadcastWithoutPermission {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BroadcastWithoutPermission {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "android.") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["sendBroadcast", "sendBroadcastAsUser", "sendOrderedBroadcast"])
        {
            let count = call.arg_count();
            let permission = if call.named("sendBroadcastAsUser") {
                call.arguments().nth(2)
            } else {
                call.arguments().nth(1)
            };
            let null_permission = permission
                .map(unparen)
                .is_some_and(|p| p.kind() == LITERAL && p.first_token().is_some_and(|t| t.kind() == NULL_KW));
            let missing = if call.named("sendBroadcastAsUser") { count == 2 } else { count == 1 };
            if missing || null_permission {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "any app can receive this broadcast").emit();
        }
    }
}
