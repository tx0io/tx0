//! An attribute name that holds a quote or `<`, as in `<div class="a"">`: a stray quote
//! became an attribute of its own, or a tag was left without its `>`.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    MalformedAttributeName,
    "malformed-attribute-name",
    Default,
    ["bug"],
    "an attribute name holds a quote or a less-than sign"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    for element in &doc.elements {
        for attr in &element.attrs {
            if attr.raw_name.contains(['"', '\'', '<']) {
                cx.report(
                    doc.attr_node(attr),
                    format!("`{}` is not an attribute name; a quote or `>` is out of place", attr.raw_name),
                )
                .emit();
            }
        }
    }
}
