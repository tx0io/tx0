//! A page declared in an encoding other than UTF-8. The HTML standard requires UTF-8, and
//! text in other encodings breaks in forms, URLs and scripts.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LegacyCharset,
    "legacy-charset",
    Recommended,
    ["bug"],
    "a page declares an encoding other than UTF-8"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        let charset = meta.lower("charset").or_else(|| {
            let content = meta.lower("content")?;
            (meta.lower("http-equiv").as_deref() == Some("content-type"))
                .then(|| {
                    content
                        .split("charset=")
                        .nth(1)
                        .map(|c| c.trim().trim_matches(['"', '\'', ';']).to_owned())
                })
                .flatten()
        });
        let Some(charset) = charset else { continue };
        if !charset.is_empty() && charset != "utf-8" && charset != "utf8" && !meta.unknown("charset") {
            at_tag(cx, &doc, meta, format!("the page is declared as `{charset}`; HTML requires UTF-8"));
        }
    }
}
