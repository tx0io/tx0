//! A `width` or `height` attribute with a unit or a percentage, such as `width="100px"`
//! or `height="50%"`. These attributes take a number of CSS pixels; the browser reads
//! `100px` as 100 and drops `%`, or ignores the value.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    DimensionWithUnit,
    "dimension-with-unit",
    Recommended,
    ["bug"],
    "a width or height attribute holds a unit"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(
            element.name.as_str(),
            "img" | "video" | "canvas" | "iframe" | "embed" | "object" | "source"
        ) {
            continue;
        }
        for name in ["width", "height"] {
            if element.unknown(name) {
                continue;
            }
            let Some(value) = element.value(name) else { continue };
            let digits = value.trim_start_matches(|c: char| c.is_ascii_digit());
            if !value.is_empty()
                && digits.len() < value.len()
                && !digits.is_empty()
                && !digits.starts_with('.')
            {
                let tag = doc.written_name(element);
                at_attr(
                    cx,
                    &doc,
                    element,
                    name,
                    format!("`{name}` on a `{tag}` is a number of pixels; `{digits}` is not read"),
                );
            }
        }
    }
}
