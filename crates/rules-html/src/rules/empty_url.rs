//! An empty `src` on an image, script, frame or media element, or an empty `href` on a
//! `link`. An empty URL means the page itself: the browser requests the page again and
//! tries to use it as an image or script.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    EmptyUrl,
    "empty-url",
    Recommended,
    ["bug", "performance"],
    "a resource URL is empty and loads the page itself"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = match element.name.as_str() {
            "img" | "script" | "iframe" | "audio" | "video" | "source" | "embed" | "track" => "src",
            "link" => "href",
            _ => continue,
        };
        if element.dynamic(name) || element.templated {
            continue;
        }
        let Some(attr) = element.attr(name) else { continue };
        if attr.value.is_some() && attr.literal().is_some_and(|v| v.trim().is_empty()) {
            let tag = doc.written_name(element);
            at_attr(
                cx,
                &doc,
                element,
                name,
                format!("the empty `{name}` makes the `{tag}` load the page itself"),
            );
        }
    }
}
