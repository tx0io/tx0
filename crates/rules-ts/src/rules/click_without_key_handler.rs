use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A `<div>` or `<span>` with `onClick` acts as a button for mouse users only. Keyboard users
/// cannot reach or trigger it unless it also handles keys, and a `<button>` does both
/// without extra code.
///
/// Reported are elements other than links, buttons and form controls with `onClick` and no
/// `onKeyDown`, `onKeyUp` or `onKeyPress`, unless they spread attributes, are hidden with
/// `aria-hidden` or have the role `presentation` or `none`.
pub(crate) struct ClickWithoutKeyHandler(RuleInfo);

impl ClickWithoutKeyHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "click-without-key-handler",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an element that is not a control reacts to clicks but not to the keyboard",
        ))
    }
}

impl Default for ClickWithoutKeyHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClickWithoutKeyHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(click) = tag.attribute("onClick") else { continue };
            if tag.spread || tag.interactive_element() || tag.handles(&["onKeyDown", "onKeyUp", "onKeyPress"])
            {
                continue;
            }
            if tag.set("aria-hidden") || tag.role().is_some_and(|r| r == "presentation" || r == "none") {
                continue;
            }
            cx.report(click, format!("this `<{}>` handles clicks but no key events", tag.name)).emit();
        }
    }
}
