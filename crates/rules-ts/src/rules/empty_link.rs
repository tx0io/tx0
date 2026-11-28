use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A link is announced by its text. A link with neither text nor a label is read as "link"
/// alone, or by its URL, and users cannot tell where it leads.
///
/// Reported are `<a>` elements with `href`, without children and without `aria-label`,
/// `aria-labelledby`, `title`, `children` or `dangerouslySetInnerHTML`, unless they spread
/// attributes or are hidden with `aria-hidden`.
pub(crate) struct EmptyLink(RuleInfo);

impl EmptyLink {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-link",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a link has no content, so assistive technology has nothing to announce for it",
        ))
    }
}

impl Default for EmptyLink {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyLink {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "a"
                || !tag.has("href")
                || tag.spread
                || tag.has_content()
                || tag.set("aria-hidden")
            {
                continue;
            }
            if ["aria-label", "aria-labelledby", "title", "children", "dangerouslySetInnerHTML"]
                .iter()
                .any(|a| tag.has(a))
            {
                continue;
            }
            cx.report(tag.opening, "this link has no content for assistive technology to announce").emit();
        }
    }
}
