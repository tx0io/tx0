use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A heading, paragraph or image that is announced as a button keeps behaving like a
/// heading: it does not take focus or react to keys by itself. A real control, or a generic
/// element made into one, serves users better.
///
/// Reported are literal widget roles on `<h1>` to `<h6>`, `<p>`, `<img>`, `<li>`, `<ul>`, `<nav>`,
/// `<article>`, `<main>`, table elements and similar, except the combinations that WAI-ARIA
/// practices use for composite widgets: list items as menu items, options, tabs, tree items
/// or rows, lists as listboxes, menus, radio groups, tab lists or trees, tables as grids and
/// cells as grid cells.
pub(crate) struct InteractiveRoleOnContentElement(RuleInfo);

impl InteractiveRoleOnContentElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "interactive-role-on-content-element",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element with a meaning of its own as content, such as a heading or list item, is given the role of a control",
        ))
    }
}

impl Default for InteractiveRoleOnContentElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InteractiveRoleOnContentElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if !a11y::CONTENT_ELEMENTS.contains(&tag.name.as_str()) {
                continue;
            }
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            if !a11y::INTERACTIVE_ROLES.contains(&role.as_str()) || allowed(&tag.name, &role) {
                continue;
            }
            cx.report(
                attr,
                format!("`<{}>` is content, but the role `{role}` announces it as a control", tag.name),
            )
            .emit();
        }
    }
}

/// Combinations of an element and a widget role that composite widgets use.
fn allowed(element: &str, role: &str) -> bool {
    match element {
        "li" => matches!(
            role,
            "menuitem"
                | "menuitemcheckbox"
                | "menuitemradio"
                | "option"
                | "row"
                | "tab"
                | "treeitem"
                | "radio"
                | "gridcell"
        ),
        "ul" | "ol" => matches!(
            role,
            "listbox"
                | "menu"
                | "menubar"
                | "radiogroup"
                | "tablist"
                | "tree"
                | "treegrid"
                | "grid"
                | "toolbar"
        ),
        "table" | "tbody" | "thead" => matches!(role, "grid" | "treegrid"),
        "td" | "th" => role == "gridcell",
        "tr" => role == "row",
        "fieldset" => role == "radiogroup",
        "nav" => matches!(role, "menu" | "menubar" | "tablist"),
        _ => false,
    }
}
