//! A `<meta http-equiv="refresh">` that reloads or redirects the page after a delay.
//! Readers lose their place, or the page moves on before they have read it, and they
//! cannot stop it. An immediate redirect, with a delay of zero, is left alone.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    TimedRefresh,
    "timed-refresh",
    Recommended,
    ["accessibility"],
    "a page refreshes or redirects itself after a delay"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        if meta.lower("http-equiv").as_deref() != Some("refresh") {
            continue;
        }
        let Some(content) = meta.lower("content") else { continue };
        let delay = content.split([';', ',']).next().unwrap_or("").trim();
        if delay.parse::<f64>().is_ok_and(|d| d > 0.0) {
            at_attr(cx, &doc, meta, "content", format!("the page refreshes itself after {delay} seconds"));
        }
    }
}
