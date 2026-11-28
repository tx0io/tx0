use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Screen readers announce an image by its `alt` text. Without one they read the file name
/// or skip the image, and the information it carries is lost. An image that only decorates
/// takes `alt=""`, which tells them to skip it.
///
/// Reported are `<img>`, `<area>` with `href` and `<input type="image">` without `alt`,
/// `aria-label` or `aria-labelledby`, unless they spread attributes or have the role
/// `presentation` or `none`.
pub(crate) struct ImgWithoutAlt(RuleInfo);

impl ImgWithoutAlt {
    pub(crate) fn new() -> Self {
        Self(info(
            "img-without-alt",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an image element has no `alt` text, so assistive technology cannot describe it",
        ))
    }
}

impl Default for ImgWithoutAlt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImgWithoutAlt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let image = match tag.name.as_str() {
                "img" => true,
                "area" => tag.has("href"),
                "input" => tag.text("type").is_some_and(|t| t.eq_ignore_ascii_case("image")),
                _ => false,
            };
            if !image || tag.spread || ["alt", "aria-label", "aria-labelledby"].iter().any(|a| tag.has(a)) {
                continue;
            }
            if tag.role().is_some_and(|r| r == "presentation" || r == "none") {
                continue;
            }
            cx.report(
                tag.opening,
                format!("this `<{}>` has no `alt` text for assistive technology", tag.name),
            )
            .emit();
        }
    }
}
