//! An event handler written as an attribute, such as `onclick="..."`. Code in attributes
//! cannot run under a Content Security Policy without `unsafe-inline`, which is what
//! protects a page against injected script, and it mixes behavior into the markup.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    InlineEventHandler,
    "inline-event-handler",
    Strict,
    ["security", "maintainability"],
    "an event handler is written inline in an attribute"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign || element.name.contains('-') {
            continue;
        }
        for attr in &element.attrs {
            let handler = attr.name.len() > 4
                && attr.name.starts_with("on")
                && attr.name.bytes().all(|b| b.is_ascii_lowercase())
                && attr.value.as_deref().is_some_and(|v| !v.trim().is_empty());
            if handler {
                cx.report(doc.attr_node(attr), format!("`{}` holds inline script", attr.raw_name)).emit();
            }
        }
    }
}
