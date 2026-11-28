use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, ATTRIBUTE_ARGS, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use super::info;

/// Classic ASP.NET rejects requests that contain markup unless validation is switched off.
/// Turning it off for an action or a property lets script reach the code, which then has to
/// encode it everywhere it is shown.
pub(crate) struct RequestValidationDisabled(RuleInfo);

impl RequestValidationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-validation-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "ASP.NET request validation is switched off with `[ValidateInput(false)]` or `[AllowHtml]`",
        ))
    }
}

impl Default for RequestValidationDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestValidationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["ValidateInput", "AllowHtml"]) {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE) {
            let Some(name) = attr.child(NAMED_TYPE) else { continue };
            let text = name.text();
            let off = (text.ends_with(b"ValidateInput")
                && attr.child(ATTRIBUTE_ARGS).is_some_and(|a| a.text().windows(5).any(|w| w == b"false")))
                || text.ends_with(b"AllowHtml");
            if off {
                cx.report(attr, "request validation is switched off here").emit();
            }
        }
    }
}
