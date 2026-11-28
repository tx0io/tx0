use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// An element with a role such as `button` or `checkbox` and a click or key handler is
/// announced as a control, but if it cannot take focus, keyboard users cannot operate it.
/// `tabIndex={0}` puts it in the page's order.
///
/// Reported are elements other than links, buttons and form controls with a literal role
/// for a single control (button, checkbox, link, menuitem, radio, switch, tab, and the
/// like; options and tree items, whose container often keeps the focus, are left out), a click, mouse or key handler, and no `tabIndex`, unless they spread
/// attributes or are disabled with `aria-disabled`.
pub(crate) struct InteractiveRoleNotFocusable(RuleInfo);

impl InteractiveRoleNotFocusable {
    pub(crate) fn new() -> Self {
        Self(info(
            "interactive-role-not-focusable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element acts as a widget, with a role and a handler, but the keyboard cannot reach it",
        ))
    }
}

impl Default for InteractiveRoleNotFocusable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InteractiveRoleNotFocusable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CONTROLS: &[&str] = &[
            "button",
            "checkbox",
            "combobox",
            "link",
            "menuitem",
            "menuitemcheckbox",
            "menuitemradio",
            "radio",
            "searchbox",
            "slider",
            "spinbutton",
            "switch",
            "tab",
            "textbox",
        ];
        for tag in a11y::tags(cx) {
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            if !CONTROLS.contains(&role.as_str())
                || tag.spread
                || tag.focusable()
                || tag.interactive_element()
            {
                continue;
            }
            if !tag.handles(a11y::INTERACTIVE_HANDLERS)
                || tag.text("aria-disabled").is_some_and(|v| v == "true")
            {
                continue;
            }
            cx.report(attr, format!("this `{role}` reacts to input but the keyboard cannot reach it")).emit();
        }
    }
}
