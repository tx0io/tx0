use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Some roles are defined together with a state that assistive technology reads: a
/// checkbox is announced as checked or not through `aria-checked`, a slider by its
/// `aria-valuenow`. Without it the widget is announced without its state.
///
/// Reported are elements whose literal `role` is checkbox, radio, switch, menuitemcheckbox
/// or menuitemradio without `aria-checked`, combobox without `aria-expanded`, heading
/// without `aria-level`, slider or meter without `aria-valuenow`, or scrollbar without
/// `aria-controls` and `aria-valuenow`, unless the element spreads attributes or is a
/// native element that supplies the state, as `<input type="checkbox">` or `<h2>`.
pub(crate) struct RoleMissingRequiredState(RuleInfo);

impl RoleMissingRequiredState {
    pub(crate) fn new() -> Self {
        Self(info(
            "role-missing-required-state",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element with a widget role lacks a state that the role requires, such as `aria-checked`",
        ))
    }
}

impl Default for RoleMissingRequiredState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoleMissingRequiredState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            if tag.spread {
                continue;
            }
            let required: &[&str] = match role.as_str() {
                "checkbox" | "radio" | "switch" | "menuitemcheckbox" | "menuitemradio" => &["aria-checked"],
                "combobox" => &["aria-expanded"],
                "heading" => &["aria-level"],
                "slider" | "meter" => &["aria-valuenow"],
                "scrollbar" => &["aria-controls", "aria-valuenow"],
                _ => continue,
            };
            let input_type = tag.text("type").map(|t| t.to_ascii_lowercase());
            let native = match role.as_str() {
                "checkbox" | "radio" | "switch" | "menuitemcheckbox" | "menuitemradio" => {
                    tag.name == "input" && matches!(input_type.as_deref(), Some("checkbox" | "radio"))
                }
                "heading" => matches!(tag.name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6"),
                "slider" => tag.name == "input" && input_type.as_deref() == Some("range"),
                "meter" => tag.name == "meter",
                "combobox" => tag.name == "select" || tag.name == "input",
                _ => false,
            };
            if native {
                continue;
            }
            if let Some(missing) = required.iter().find(|r| !tag.has(r)) {
                cx.report(attr, format!("the role `{role}` needs `{missing}`, which this element lacks"))
                    .emit();
            }
        }
    }
}
