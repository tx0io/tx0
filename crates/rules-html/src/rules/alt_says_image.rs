//! An `alt` text that starts with "image of" or "picture of". Screen readers already
//! announce an image as one, so the words are heard twice.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    AltSaysImage,
    "alt-says-image",
    Strict,
    ["accessibility", "style"],
    "a text alternative announces that it is an image"
);

const PREFIXES: &[&str] = &[
    "image of ",
    "picture of ",
    "photo of ",
    "graphic of ",
    "an image of ",
    "a picture of ",
    "a photo of ",
    "photograph of ",
    "a photograph of ",
    "image: ",
    "picture: ",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, img) in doc.named("img") {
        let Some(alt) = img.lower("alt") else { continue };
        if PREFIXES.iter().any(|p| alt.starts_with(p)) {
            at_attr(
                cx,
                &doc,
                img,
                "alt",
                "the `alt` text says it is an image, which screen readers announce already",
            );
        }
    }
}
