use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Keyboard users expect each stop of the tab order to be something they can operate.
/// Content that takes focus adds stops that do nothing. Scrollable regions are the usual
/// exception, which is why this rule is strict.
///
/// Reported are literal `tabIndex` values of 0 or more on elements that are neither
/// controls by their HTML semantics nor have a widget role or the role `tabpanel`.
pub(crate) struct FocusableContentElement(RuleInfo);

impl FocusableContentElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "focusable-content-element",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an element that is not a control is put into the keyboard order with `tabIndex`",
        ))
    }
}

impl Default for FocusableContentElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FocusableContentElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(attr) = tag.attribute("tabIndex") else { continue };
            let Some(index) = tag.text("tabIndex").and_then(|t| t.trim().parse::<f64>().ok()) else {
                continue;
            };
            if index < 0.0 || tag.interactive_element() || tag.spread {
                continue;
            }
            if tag.role().is_some_and(|r| a11y::INTERACTIVE_ROLES.contains(&r.as_str()) || r == "tabpanel")
                || tag.role().is_some_and(|r| !a11y::known_role(&r))
            {
                continue;
            }
            if tag.value("role").is_some_and(|v| v.text().is_none()) {
                continue;
            }
            cx.report(
                attr,
                format!("this `<{}>` is not a control but takes a stop in the keyboard order", tag.name),
            )
            .emit();
        }
    }
}
