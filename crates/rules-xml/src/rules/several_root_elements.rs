//! A document with more than one element at the top level. XML allows exactly one root
//! element; parsers stop at the second.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SeveralRootElements,
    "several-root-elements",
    Default,
    ["bug"],
    "a document has more than one root element"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let doc = Doc::of(cx);
    for element in doc.elements.iter().filter(|e| e.parent.is_none()).skip(1) {
        at_tag(cx, &doc, element, "a document has one root element; this is a second one");
    }
}
