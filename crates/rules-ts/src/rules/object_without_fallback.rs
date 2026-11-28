use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// What an `<object>` embeds is often opaque to assistive technology. Its content is shown
/// in its place when the object cannot be, and serves as its description; a title or
/// `aria-label` names it.
///
/// Reported are `<object>` elements without content, `title`, `aria-label` or
/// `aria-labelledby`, unless they spread attributes or are hidden with `aria-hidden`.
pub(crate) struct ObjectWithoutFallback(RuleInfo);

impl ObjectWithoutFallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-without-fallback",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `<object>` has neither content to fall back on nor a label",
        ))
    }
}

impl Default for ObjectWithoutFallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectWithoutFallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "object" || tag.spread || tag.has_content() || tag.set("aria-hidden") {
                continue;
            }
            if ["title", "aria-label", "aria-labelledby", "children"].iter().any(|a| tag.has(a)) {
                continue;
            }
            cx.report(tag.opening, "this `<object>` has no fallback content and no label").emit();
        }
    }
}
