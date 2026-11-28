use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// `aria-activedescendant` tells assistive technology which child of a focused composite
/// widget is active. It only works while the element itself has focus, so an element that
/// the keyboard cannot reach never announces it.
///
/// Reported are elements with `aria-activedescendant` that are neither form controls nor
/// links nor have a `tabIndex`, unless they spread attributes.
pub(crate) struct ActiveDescendantNotFocusable(RuleInfo);

impl ActiveDescendantNotFocusable {
    pub(crate) fn new() -> Self {
        Self(info(
            "active-descendant-not-focusable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element names its active descendant with `aria-activedescendant` but cannot take focus",
        ))
    }
}

impl Default for ActiveDescendantNotFocusable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ActiveDescendantNotFocusable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(attr) = tag.attribute("aria-activedescendant") else { continue };
            if tag.spread || tag.focusable() {
                continue;
            }
            cx.report(
                attr,
                format!("this `<{}>` uses `aria-activedescendant` but cannot take focus", tag.name),
            )
            .emit();
        }
    }
}
