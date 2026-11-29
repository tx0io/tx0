//! An `alt` text that says nothing about the image: a file name such as `banner.png`, or
//! a placeholder word such as `image`, `photo` or `spacer`. A screen reader reads it out,
//! which tells the listener only that there is an image.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    UninformativeAlt,
    "uninformative-alt",
    Recommended,
    ["accessibility"],
    "the text alternative of an image is a file name or a placeholder word"
);

const PLACEHOLDERS: &[&str] = &[
    "image",
    "img",
    "picture",
    "pic",
    "photo",
    "photograph",
    "graphic",
    "spacer",
    "alt",
    "alt text",
    "untitled",
    "blank",
    "null",
    "undefined",
    "image description",
    "insert alt text",
    "alternative text",
    "todo",
];

const IMAGE_EXTENSIONS: &[&str] =
    &[".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".avif", ".bmp", ".ico"];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "img" | "area")
            && element.input_type().as_deref() != Some("image")
        {
            continue;
        }
        let Some(alt) = element.lower("alt") else { continue };
        let file = IMAGE_EXTENSIONS.iter().any(|e| alt.ends_with(e)) && !alt.contains(' ');
        if file {
            at_attr(cx, &doc, element, "alt", "the `alt` text is a file name; describe what the image shows");
        } else if PLACEHOLDERS.contains(&alt.as_str()) {
            at_attr(cx, &doc, element, "alt", format!("the `alt` text `{alt}` says nothing about the image"));
        }
    }
}
