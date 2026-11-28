//! `<meta http-equiv="Content-Type" content="text/html; charset=...">` where
//! `<meta charset="...">` says the same in a form that is shorter and harder to get wrong.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LegacyContentTypeMeta,
    "legacy-content-type-meta",
    Strict,
    ["style"],
    "the encoding is declared with the long http-equiv form"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        if meta.lower("http-equiv").as_deref() == Some("content-type")
            && meta.lower("content").is_some_and(|c| c.contains("charset"))
        {
            at_tag(cx, &doc, meta, "`<meta charset=\"utf-8\">` declares the encoding more simply");
        }
    }
}
