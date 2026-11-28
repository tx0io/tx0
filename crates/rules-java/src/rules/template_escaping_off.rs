use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// Template engines escape values by default so that user input cannot inject scripts.
/// Switching escaping off for the whole engine makes every template responsible for it.
///
/// Reported is `escapeHTML(false)`, `autoEscaping(false)` and `setAutoEscaping(false)`.
pub(crate) struct TemplateEscapingOff(RuleInfo);

impl TemplateEscapingOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-escaping-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "automatic HTML escaping of a template engine is switched off, so values reach the page as markup",
        ))
    }
}

impl Default for TemplateEscapingOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TemplateEscapingOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["escapeHTML", "autoEscaping", "setAutoEscaping"]) {
            if call.arg_count() == 1 && call.arguments().next().is_some_and(|a| a.text() == b"false") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "values reach the page without HTML escaping").emit();
        }
    }
}
