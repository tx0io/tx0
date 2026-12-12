//! A `<` inside an attribute value. XML requires `&lt;` there; parsers reject the
//! document.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    LessThanInValue,
    "less-than-in-value",
    Default,
    ["bug"],
    "an attribute value holds an unescaped less-than sign"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for attr in &element.attrs {
            if attr.value.as_deref().is_some_and(|v| v.contains('<')) {
                cx.report(doc.attr_node(attr), "a `<` in an attribute value must be written `&lt;`").emit();
            }
        }
    }
}
