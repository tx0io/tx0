//! A `javascript:` URL in `href`, `src`, `action` or `formaction`. The code runs in the
//! page when the link is followed, which a Content Security Policy forbids without
//! `unsafe-inline`; it also breaks opening the link in a new tab and middle clicks. A
//! button, or a link with a real address and a listener, does the same without it.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    JavascriptUrl,
    "javascript-url",
    Recommended,
    ["security"],
    "a URL attribute runs script through a javascript: URL"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for name in ["href", "src", "action", "formaction", "data"] {
            let Some(attr) = element.attr(name) else { continue };
            let Some(value) = attr.decoded() else { continue };
            let compact: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            if compact.to_ascii_lowercase().starts_with("javascript:") {
                cx.report(doc.attr_node(attr), format!("`{name}` runs script through a `javascript:` URL"))
                    .emit();
            }
        }
    }
}
