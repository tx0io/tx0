//! An element name that HTML does not define and that is not a custom element, which
//! needs a hyphen, such as `<tabel>` or `<buton>`. The browser makes it an unknown inline
//! element without meaning or behavior.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    UnknownElement,
    "unknown-element",
    Recommended,
    ["bug"],
    "an element name is not part of HTML and is not a custom element"
);

/// Names that template frameworks use in HTML files.
const FRAMEWORK: &[&str] = &[
    "transition",
    "component",
    "keep-alive",
    "teleport",
    "suspense",
    "router-view",
    "router-link",
    "content",
    "shadow",
    "element",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = element.name.as_str();
        if element.foreign || name.contains(['-', ':', '{', '%', '$', '@', '[', '.']) || name.is_empty() {
            continue;
        }
        if tx0_html::HTML_ELEMENTS.contains(&name)
            || FRAMEWORK.contains(&name)
            || name == "svg"
            || name == "math"
        {
            continue;
        }
        if !name.bytes().all(|b| b.is_ascii_alphanumeric()) || name.bytes().any(|b| b.is_ascii_uppercase()) {
            continue;
        }
        let written = doc.written_name(element);
        if written.bytes().any(|b| b.is_ascii_uppercase())
            && written.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
        {
            // A capitalized name is a component of a framework, such as `<MyWidget>`.
            continue;
        }
        at_tag(
            cx,
            &doc,
            element,
            format!("`<{written}>` is not an HTML element; custom elements need a hyphen"),
        );
    }
}
