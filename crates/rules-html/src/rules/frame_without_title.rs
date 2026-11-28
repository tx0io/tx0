//! An `iframe` or `frame` without `title`: screen readers list the frames of a page by
//! title, and an untitled one is announced by its address or not at all. Frames hidden with
//! the `hidden` attribute, `aria-hidden="true"` or `display: none` are left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    FrameWithoutTitle,
    "frame-without-title",
    Recommended,
    ["accessibility"],
    "an inline frame has no title"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "iframe" | "frame") || element.templated {
            continue;
        }
        if ["title", "aria-label", "aria-labelledby"].iter().any(|a| element.bound(a)) {
            continue;
        }
        let style = element.lower("style").unwrap_or_default().replace(' ', "");
        let hidden = element.has("hidden")
            || element.lower("aria-hidden").as_deref() == Some("true")
            || style.contains("display:none")
            || style.contains("visibility:hidden")
            || (element.value("width") == Some("0") && element.value("height") == Some("0"));
        if !hidden {
            let name = doc.written_name(element);
            at_tag(cx, &doc, element, format!("the `{name}` has no `title` saying what it shows"));
        }
    }
}
