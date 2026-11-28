//! A script loaded in the head without `defer`, `async` or `type="module"`. The browser
//! stops building the page until the file has been downloaded and run, which delays
//! everything the reader sees.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    BlockingHeadScript,
    "blocking-head-script",
    Strict,
    ["performance"],
    "a script in the head blocks rendering"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, script) in doc.named("script") {
        if !script.has("src") || script.has("defer") || script.has("async") || script.templated {
            continue;
        }
        if script.lower("type").is_some_and(|t| t == "module" || !t.contains("javascript")) {
            continue;
        }
        if doc.ancestors(index).any(|a| doc.elements[a].name == "head") {
            at_tag(cx, &doc, script, "the script blocks rendering; add `defer`");
        }
    }
}
