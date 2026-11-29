use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Focus that jumps to a field on load scrolls the page and skips the content before it, so
/// screen reader users miss it and keyboard users lose their place.
///
/// Reported are `autoFocus` and `autofocus` attributes that are not set to `false`.
pub(crate) struct FocusTakenOnLoad(RuleInfo);

impl FocusTakenOnLoad {
    pub(crate) fn new() -> Self {
        Self(info(
            "focus-taken-on-load",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an element takes focus by itself when the page loads, with `autoFocus`",
        ))
    }
}

impl Default for FocusTakenOnLoad {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FocusTakenOnLoad {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            for name in ["autoFocus", "autofocus"] {
                if let Some(attr) = tag.attribute(name).filter(|_| tag.set(name)) {
                    if tag.text(name).is_some_and(|t| t == "false") {
                        continue;
                    }
                    cx.report(attr, "this element takes focus on its own when it is shown").emit();
                }
            }
        }
    }
}
