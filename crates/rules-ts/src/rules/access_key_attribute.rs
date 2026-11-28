use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Shortcuts set with `accessKey` clash with those of browsers, screen readers and operating
/// systems, differ between platforms and are not announced to users, so they rarely help and
/// often get in the way.
///
/// Reported are `accessKey` attributes with a value other than an empty string.
pub(crate) struct AccessKeyAttribute(RuleInfo);

impl AccessKeyAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "access-key-attribute",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an element defines a keyboard shortcut with `accessKey`",
        ))
    }
}

impl Default for AccessKeyAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccessKeyAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(attr) = tag.attribute("accessKey") else { continue };
            if tag.text("accessKey").is_some_and(|t| t.is_empty()) {
                continue;
            }
            cx.report(
                attr,
                "`accessKey` defines a shortcut that may clash with those of browsers and screen readers",
            )
            .emit();
        }
    }
}
