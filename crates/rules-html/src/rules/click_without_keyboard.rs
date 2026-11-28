//! A click handler on an element that is neither interactive nor focusable, such as a
//! `div` with `onclick`. Keyboard users cannot reach it or trigger it. Elements with a
//! `role`, a `tabindex` or a keyboard handler are left alone, since they have been made
//! operable some other way.

use tx0_rule::Context;

use super::{at_tag, interactive};
use crate::doc::Doc;

declare!(
    ClickWithoutKeyboard,
    "click-without-keyboard",
    Recommended,
    ["accessibility"],
    "an element reacts to clicks but cannot be used from the keyboard"
);

const CLICK: &[&str] = &[
    "onclick",
    "(click)",
    "@click",
    "v-on:click",
    "ng-click",
    "x-on:click",
    "@click.prevent",
    "@click.stop",
];

const PASSIVE: &[&str] = &[
    "div", "span", "li", "p", "td", "tr", "section", "article", "img", "i", "b", "strong", "em", "h1", "h2",
    "h3", "h4", "h5", "h6", "header", "footer", "ul", "ol", "dl", "dt", "dd", "figure", "label", "aside",
    "main", "nav",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !PASSIVE.contains(&element.name.as_str()) || interactive(element) || element.templated {
            continue;
        }
        if !element.attrs.iter().any(|a| CLICK.contains(&a.name.as_str())) {
            continue;
        }
        let operable = element.bound("role")
            || element.bound("tabindex")
            || element.attrs.iter().any(|a| a.name.contains("key"))
            || element.bound("contenteditable");
        if !operable {
            let name = doc.written_name(element);
            at_tag(
                cx,
                &doc,
                element,
                format!("the `{name}` reacts to clicks but not to the keyboard, and takes no focus"),
            );
        }
    }
}
