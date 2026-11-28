//! A page with two `title` elements, two `base` elements or two character encoding
//! declarations. Browsers use only one of them, so the other has no effect.

use tx0_rule::Context;

use crate::doc::{Doc, El};

declare!(
    RepeatedHeadElement,
    "repeated-head-element",
    Default,
    ["bug"],
    "a page has a second title, base or encoding declaration"
);

fn kind(element: &El) -> Option<&'static str> {
    match element.name.as_str() {
        "title" if !element.foreign => Some("a `title`"),
        "base" => Some("a `base`"),
        "meta" if element.has("charset") => Some("an encoding declaration"),
        _ => None,
    }
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for (index, element) in doc.elements.iter().enumerate() {
        if element.in_template
            || doc.ancestors(index).any(|a| matches!(doc.elements[a].name.as_str(), "noscript" | "svg"))
        {
            continue;
        }
        let Some(what) = kind(element) else { continue };
        if let Some(&(_, first)) = seen.iter().find(|(k, _)| *k == what) {
            cx.report(doc.tag(element), format!("the page has {what} already; only one counts"))
                .label(doc.tag(&doc.elements[first]), "the first one")
                .emit();
        } else {
            seen.push((what, index));
        }
    }
}
