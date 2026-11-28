//! A `script` element in an SVG file. Opened directly or embedded with `object`, the
//! image runs the script with the rights of the site that serves it (CWE-79).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(SvgScript, "svg-script", Recommended, ["security", "cwe-79"], "an SVG image holds a script");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "svg") {
        return;
    }
    for (_, script) in doc.named("script") {
        at_tag(cx, &doc, script, "the SVG runs script when opened or embedded");
    }
}
