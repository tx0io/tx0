use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Screen readers announce a frame by its `title`. Without one, users cannot tell frames
/// apart or decide whether to enter one.
///
/// Reported are `<iframe>` elements without a `title`, or with an empty one, unless they
/// spread attributes.
pub(crate) struct UntitledIframe(RuleInfo);

impl UntitledIframe {
    pub(crate) fn new() -> Self {
        Self(info(
            "untitled-iframe",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `<iframe>` has no title that tells assistive technology what it shows",
        ))
    }
}

impl Default for UntitledIframe {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UntitledIframe {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "iframe" || tag.spread {
                continue;
            }
            let empty = tag.text("title").is_some_and(|t| t.trim().is_empty());
            if !tag.has("title") || empty {
                cx.report(tag.opening, "this `<iframe>` has no title for assistive technology").emit();
            }
        }
    }
}
