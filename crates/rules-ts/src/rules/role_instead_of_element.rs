use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// `<div role="button">` announces a button but behaves like none: it is not focusable, does
/// not react to Enter or Space and is not disabled by `disabled`. The element that has the
/// role natively brings all of that.
///
/// Reported are `<div>` and `<span>` elements with one of the roles button, checkbox, link,
/// heading, img, list, listitem, navigation, main, table, textbox, radio, separator,
/// progressbar, slider, dialog, article and figure.
pub(crate) struct RoleInsteadOfElement(RuleInfo);

impl RoleInsteadOfElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "role-instead-of-element",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a generic `<div>` or `<span>` is given a role that an HTML element provides with its behaviour",
        ))
    }
}

impl Default for RoleInsteadOfElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoleInsteadOfElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "div" && tag.name != "span" {
                continue;
            }
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            let Some(element) = native(&role) else { continue };
            cx.report(attr, format!("the role `{role}` is what {element} provides natively")).emit();
        }
    }
}

/// The element that has a role natively.
fn native(role: &str) -> Option<&'static str> {
    Some(match role {
        "button" => "`<button>`",
        "checkbox" => "`<input type=\"checkbox\">`",
        "link" => "`<a href>`",
        "heading" => "`<h1>` to `<h6>`",
        "img" => "`<img>`",
        "list" => "`<ul>`",
        "listitem" => "`<li>`",
        "navigation" => "`<nav>`",
        "main" => "`<main>`",
        "table" => "`<table>`",
        "textbox" => "`<input>`",
        "radio" => "`<input type=\"radio\">`",
        "separator" => "`<hr>`",
        "progressbar" => "`<progress>`",
        "slider" => "`<input type=\"range\">`",
        "dialog" => "`<dialog>`",
        "article" => "`<article>`",
        "figure" => "`<figure>`",
        _ => return None,
    })
}
