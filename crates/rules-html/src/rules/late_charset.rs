//! A character encoding declaration that starts after the first 1024 bytes of the page.
//! Browsers look for it only there; past that point they have guessed the encoding
//! already, and text may come out garbled.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LateCharset,
    "late-charset",
    Recommended,
    ["bug"],
    "the character encoding is declared too late in the page"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        let declares = meta.has("charset")
            || meta.lower("http-equiv").as_deref() == Some("content-type")
                && meta.lower("content").is_some_and(|c| c.contains("charset"));
        if declares && doc.tag(meta).text_range().start > 1024 && !meta.in_template {
            at_tag(
                cx,
                &doc,
                meta,
                "the encoding is declared after the first 1024 bytes, where browsers stop looking",
            );
        }
    }
}
