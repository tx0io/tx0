use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A button with an unknown `type` falls back to `submit`, so a button meant to only run a
/// script submits its form.
///
/// Reported are literal `type` values of `<button>` other than `button`, `submit` and
/// `reset`, compared without regard to case.
pub(crate) struct InvalidButtonType(RuleInfo);

impl InvalidButtonType {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-button-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `<button>` has a `type` other than `button`, `submit` or `reset`",
        ))
    }
}

impl Default for InvalidButtonType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidButtonType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "button" {
                continue;
            }
            let (Some(attr), Some(kind)) = (tag.attribute("type"), tag.text("type")) else { continue };
            if !matches!(kind.to_ascii_lowercase().as_str(), "button" | "submit" | "reset") {
                cx.report(attr, format!("\"{kind}\" is not a button type, so the button submits its form"))
                    .emit();
            }
        }
    }
}
