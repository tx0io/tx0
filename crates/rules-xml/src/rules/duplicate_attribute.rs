//! An attribute written twice on one element. XML forbids it; parsers reject the document.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    DuplicateAttribute,
    "duplicate-attribute",
    Default,
    ["bug"],
    "an element has the same attribute twice"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for (i, attr) in element.attrs.iter().enumerate() {
            if let Some(first) = element.attrs[..i].iter().find(|a| a.name == attr.name) {
                cx.report(doc.attr_node(attr), format!("`{}` is set twice on this element", attr.name))
                    .label(doc.attr_node(first), "set here first")
                    .emit();
            }
        }
    }
}
