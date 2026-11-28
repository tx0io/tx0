//! `/>` at the end of the start tag of an HTML element that is not void, such as `<div/>`
//! or `<script src="a.js"/>`. HTML ignores the slash: the element stays open and swallows
//! what follows. Inside `svg` and `math` the slash does close the element, and those are left
//! alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SelfClosingNonVoid,
    "self-closing-non-void",
    Default,
    ["bug"],
    "a non-void HTML element is written as self-closing, which leaves it open"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !element.self_closed || element.foreign || tx0_html::kind::is_void(element.name.as_bytes()) {
            continue;
        }
        if !tx0_html::HTML_ELEMENTS.contains(&element.name.as_str()) {
            continue;
        }
        let name = doc.written_name(element);
        at_tag(
            cx,
            &doc,
            element,
            format!("`<{name}/>` does not close the element in HTML; write `<{name}></{name}>`"),
        );
    }
}
