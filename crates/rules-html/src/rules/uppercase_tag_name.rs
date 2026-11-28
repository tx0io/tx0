//! A tag or attribute name written in uppercase, such as `<DIV>` or `ONCLICK`. HTML does
//! not care, but lowercase is the convention, and mixing both makes searching harder.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(UppercaseTagName, "uppercase-tag-name", Strict, ["style"], "a tag name is written in uppercase");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign || !tx0_html::HTML_ELEMENTS.contains(&element.name.as_str()) {
            continue;
        }
        let written = doc.written_name(element);
        if written.bytes().any(|b| b.is_ascii_uppercase()) {
            at_tag(
                cx,
                &doc,
                element,
                format!("`{written}` is written in uppercase; HTML names are lowercase by convention"),
            );
        }
    }
}
