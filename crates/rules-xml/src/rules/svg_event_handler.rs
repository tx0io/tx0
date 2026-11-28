//! An event handler attribute such as `onload` in an SVG file. Like a script element, it
//! runs code with the rights of the site that serves the image (CWE-79).

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    SvgEventHandler,
    "svg-event-handler",
    Recommended,
    ["security", "cwe-79"],
    "an SVG image holds an event handler"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "svg") {
        return;
    }
    let mut found = Vec::new();
    for element in &doc.elements {
        for attr in &element.attrs {
            if attr.name.len() > 4
                && attr.name.starts_with("on")
                && attr.name.bytes().all(|b| b.is_ascii_lowercase())
            {
                found.push((doc.attr_node(attr), attr.name.clone()));
            }
        }
    }
    for (node, name) in found {
        cx.report(node, format!("`{name}` runs script when the SVG is opened or embedded")).emit();
    }
}
