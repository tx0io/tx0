//! `<meta http-equiv="X-UA-Compatible">`. It chose a rendering mode of Internet Explorer,
//! which no supported browser has.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    CompatibilityModeMeta,
    "compatibility-mode-meta",
    Strict,
    ["maintainability"],
    "a page selects a rendering mode of Internet Explorer"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        if meta.lower("http-equiv").as_deref() == Some("x-ua-compatible") {
            at_tag(cx, &doc, meta, "the compatibility mode applies only to Internet Explorer");
        }
    }
}
