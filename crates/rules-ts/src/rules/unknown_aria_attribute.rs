use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Browsers ignore `aria-` attributes they do not know, so a misspelled one such as
/// `aria-labeledby` leaves the element without the label or state it was meant to have.
///
/// Reported are attributes that start with `aria-` and are not states or properties of
/// WAI-ARIA 1.2.
pub(crate) struct UnknownAriaAttribute(RuleInfo);

impl UnknownAriaAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-aria-attribute",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an attribute starts with `aria-` but is not a state or property that WAI-ARIA defines",
        ))
    }
}

impl Default for UnknownAriaAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownAriaAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            for attr in tag.attributes() {
                let Some(name) = crate::jsx::attribute_name(*attr) else { continue };
                if name.starts_with("aria-") && a11y::aria_type(&name).is_none() {
                    cx.report(*attr, format!("`{name}` is not an ARIA state or property")).emit();
                }
            }
        }
    }
}
