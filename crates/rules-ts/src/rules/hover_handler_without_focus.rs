use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Content shown on `onMouseOver` or hidden on `onMouseOut` stays out of reach for people who
/// use a keyboard or a switch device. `onFocus` and `onBlur` give them the same behaviour.
///
/// Reported are elements with `onMouseOver` and no `onFocus`, or with `onMouseOut` and no
/// `onBlur`, unless they spread attributes.
pub(crate) struct HoverHandlerWithoutFocus(RuleInfo);

impl HoverHandlerWithoutFocus {
    pub(crate) fn new() -> Self {
        Self(info(
            "hover-handler-without-focus",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element reacts to the mouse pointer entering or leaving it but not to keyboard focus",
        ))
    }
}

impl Default for HoverHandlerWithoutFocus {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HoverHandlerWithoutFocus {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.spread {
                continue;
            }
            for (mouse, key) in [("onMouseOver", "onFocus"), ("onMouseOut", "onBlur")] {
                if let Some(attr) = tag.attribute(mouse).filter(|_| !tag.has(key)) {
                    cx.report(attr, format!("`{mouse}` has no `{key}` counterpart for keyboard users"))
                        .emit();
                }
            }
        }
    }
}
