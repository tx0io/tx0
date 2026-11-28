use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// `aria-hidden="true"` removes an element from what screen readers present, but a keyboard
/// still reaches it if it is focusable. Users then land on something that is announced as
/// nothing.
///
/// Reported are links with `href`, buttons, form controls and elements with a `tabIndex` of
/// 0 or more that have `aria-hidden` set to true.
pub(crate) struct HiddenFocusableElement(RuleInfo);

impl HiddenFocusableElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "hidden-focusable-element",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element that the keyboard can focus is hidden from assistive technology with `aria-hidden`",
        ))
    }
}

impl Default for HiddenFocusableElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HiddenFocusableElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let hidden = tag.text("aria-hidden").is_some_and(|v| v == "true");
            if !hidden || !tag.focusable() || tag.has("disabled") {
                continue;
            }
            if tag.text("tabIndex").is_some_and(|t| t.trim().starts_with('-'))
                || tag.value("tabIndex").is_some_and(|v| v.text().is_none())
            {
                continue;
            }
            let Some(attr) = tag.attribute("aria-hidden") else { continue };
            cx.report(
                attr,
                format!(
                    "this `<{}>` is hidden from assistive technology but the keyboard still reaches it",
                    tag.name
                ),
            )
            .emit();
        }
    }
}
