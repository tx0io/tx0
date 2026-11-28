use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use crate::syntax::calls_named;

use super::info;

/// The antiforgery token keeps other sites from submitting forms on behalf of a signed-in
/// user. `[IgnoreAntiforgeryToken]` and `DisableAntiforgery()` remove that protection; for
/// endpoints that use cookie authentication, that allows cross-site request forgery.
pub(crate) struct AntiforgeryDisabled(RuleInfo);

impl AntiforgeryDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "antiforgery-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-352"],
            "the antiforgery check is switched off for an action, controller or endpoint",
        ))
    }
}

impl Default for AntiforgeryDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AntiforgeryDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Antiforgery"]) {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE) {
            let Some(name) = attr.child(NAMED_TYPE) else { continue };
            if name.text().ends_with(b"IgnoreAntiforgeryToken")
                || name.text().ends_with(b"IgnoreAntiforgeryTokenAttribute")
            {
                cx.report(attr, "the antiforgery check is switched off here").emit();
            }
        }
        for call in calls_named(cx, &["DisableAntiforgery"]) {
            cx.report(call.node, "the antiforgery check is switched off here").emit();
        }
    }
}
