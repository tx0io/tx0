//! An interactive element inside a link or button, such as a button in a link or a link in
//! a button. The HTML content model does not allow it: browsers disagree on which element
//! gets the click, and assistive technology announces one and hides the other.

use tx0_rule::Context;

use super::interactive;
use crate::doc::Doc;

declare!(
    NestedInteractive,
    "nested-interactive",
    Default,
    ["bug", "accessibility"],
    "an interactive element is nested inside a link or button"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, element) in doc.elements.iter().enumerate() {
        if element.foreign || !interactive(element) || element.templated {
            continue;
        }
        let outer = doc.ancestors(index).find(|&a| {
            let a = &doc.elements[a];
            (a.name == "a" && a.bound("href")) || a.name == "button"
        });
        let Some(outer) = outer else { continue };
        let outer = &doc.elements[outer];
        if outer.templated {
            continue;
        }
        let (inner_name, outer_name) = (doc.written_name(element), doc.written_name(outer));
        cx.report(doc.tag(element), format!("a `{inner_name}` inside a `{outer_name}` is not allowed"))
            .label(doc.tag(outer), "inside this")
            .emit();
    }
}
