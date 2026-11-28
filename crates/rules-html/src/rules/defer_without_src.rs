//! `defer` or `async` on a classic inline script. Both apply only to scripts loaded with
//! `src`; the inline script runs at once, before the code it was meant to wait for.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;
use crate::script::{ScriptKind, kind_of};

declare!(
    DeferWithoutSrc,
    "defer-without-src",
    Recommended,
    ["bug"],
    "an inline script is marked defer or async, which has no effect"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, script) in doc.named("script") {
        if script.bound("src") || script.templated || kind_of(script) != Some(ScriptKind::Classic) {
            continue;
        }
        for name in ["defer", "async"] {
            if script.has(name) {
                at_attr(
                    cx,
                    &doc,
                    script,
                    name,
                    format!("`{name}` has no effect on an inline script, which runs at once"),
                );
            }
        }
    }
}
