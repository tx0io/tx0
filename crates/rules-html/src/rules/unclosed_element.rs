//! An element whose end tag is required but missing: a `div`, `span` or `a` that is
//! closed only because its parent or the file ends. Everything up to that point is inside
//! it, which is rarely what was meant. Elements whose end tag the standard lets one leave
//! out, such as `li` and `p`, are left alone, and so are parts of pages, which may close
//! in another file.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(UnclosedElement, "unclosed-element", Recommended, ["bug"], "an element is never closed");

/// Elements whose end tag may be left out.
const OPTIONAL_END: &[&str] = &[
    "html", "head", "body", "li", "dt", "dd", "p", "rt", "rp", "rb", "rtc", "optgroup", "option", "colgroup",
    "caption", "thead", "tbody", "tfoot", "tr", "td", "th",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    for element in &doc.elements {
        if element.has_end_tag || element.self_closed || tx0_html::kind::is_void(element.name.as_bytes()) {
            continue;
        }
        if OPTIONAL_END.contains(&element.name.as_str()) || element.foreign || element.templated {
            continue;
        }
        let name = doc.written_name(element);
        at_tag(cx, &doc, element, format!("the `{name}` has no end tag; it ends only where its parent does"));
    }
}
