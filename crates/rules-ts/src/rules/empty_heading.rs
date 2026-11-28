use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Screen reader users move through a page by its headings. An empty heading appears in that
/// list without a name, which leaves them guessing.
///
/// Reported are `<h1>` to `<h6>` without children and without `aria-label`,
/// `aria-labelledby`, `children` or `dangerouslySetInnerHTML`, unless they spread
/// attributes or are hidden with `aria-hidden`.
pub(crate) struct EmptyHeading(RuleInfo);

impl EmptyHeading {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-heading",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `<h1>` to `<h6>` renders with nothing inside",
        ))
    }
}

impl Default for EmptyHeading {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyHeading {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let heading = matches!(tag.name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
            if !heading || tag.spread || tag.has_content() || tag.set("aria-hidden") {
                continue;
            }
            if ["aria-label", "aria-labelledby", "children", "dangerouslySetInnerHTML"]
                .iter()
                .any(|a| tag.has(a))
            {
                continue;
            }
            cx.report(tag.opening, format!("this `<{}>` has no content", tag.name)).emit();
        }
    }
}
