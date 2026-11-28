//! A cross-origin script or stylesheet with `integrity` but no `crossorigin`. The browser
//! fetches it without CORS, cannot read the response to check the hash, and refuses to
//! use the file: the page loses its script or styles.

use tx0_rule::Context;

use super::at_tag;
use super::cdn_without_integrity::host;
use crate::doc::Doc;

declare!(
    IntegrityWithoutCrossorigin,
    "integrity-without-crossorigin",
    Default,
    ["bug", "security"],
    "a cross-origin file with an integrity hash is fetched without CORS, so the check fails"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = match element.name.as_str() {
            "script" => "src",
            "link" => "href",
            _ => continue,
        };
        if !element.has("integrity") || element.bound("crossorigin") || element.templated {
            continue;
        }
        let Some(url) = element.value(name) else { continue };
        if host(url).is_some_and(|h| !h.is_empty()) {
            at_tag(
                cx,
                &doc,
                element,
                "the file has `integrity` but no `crossorigin`, so the browser refuses it",
            );
        }
    }
}
