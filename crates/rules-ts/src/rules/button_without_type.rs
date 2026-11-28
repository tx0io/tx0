use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A button without `type` is a submit button. Inside a form, a button meant only to run a
/// script then also submits the form. Writing the type says which one was meant.
///
/// Reported are `<button>` elements without `type`, unless they spread attributes.
pub(crate) struct ButtonWithoutType(RuleInfo);

impl ButtonWithoutType {
    pub(crate) fn new() -> Self {
        Self(info(
            "button-without-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `<button>` has no `type`, so it submits the form it is in",
        ))
    }
}

impl Default for ButtonWithoutType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ButtonWithoutType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name == "button" && !tag.spread && !tag.has("type") {
                cx.report(tag.opening, "this `<button>` has no `type`, so inside a form it submits it")
                    .emit();
            }
        }
    }
}
