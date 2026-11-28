//! An `iframe` sandbox with both `allow-scripts` and `allow-same-origin`. A framed page of
//! the same origin can then remove its own sandbox through script, so the sandbox protects
//! nothing.

use tx0_rule::Context;

use super::{at_attr, tokens};
use crate::doc::Doc;

declare!(
    SandboxEscape,
    "sandbox-escape",
    Recommended,
    ["security"],
    "an iframe sandbox allows scripts and the same origin together"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, iframe) in doc.named("iframe") {
        let Some(sandbox) = iframe.value("sandbox") else { continue };
        let flags = tokens(sandbox);
        if flags.iter().any(|f| f == "allow-scripts") && flags.iter().any(|f| f == "allow-same-origin") {
            at_attr(
                cx,
                &doc,
                iframe,
                "sandbox",
                "with `allow-scripts` and `allow-same-origin`, the framed page can lift its sandbox",
            );
        }
    }
}
