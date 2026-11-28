//! An attribute written twice in one tag. The browser keeps the first and drops the
//! second, so the value that looks like it applies, often the one added later, does not.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(DuplicateAttribute, "duplicate-attribute", Default, ["bug"], "a tag has the same attribute twice");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.templated {
            continue;
        }
        for (i, attr) in element.attrs.iter().enumerate() {
            if let Some(first) = element.attrs[..i].iter().find(|a| a.name == attr.name) {
                cx.report(
                    doc.attr_node(attr),
                    format!("`{}` is set above already; the browser keeps the first", attr.raw_name),
                )
                .label(doc.attr_node(first), "the value that applies")
                .emit();
            }
        }
    }
}
