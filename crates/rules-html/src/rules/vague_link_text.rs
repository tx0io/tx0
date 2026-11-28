//! A link whose whole text is "click here", "read more" or the like. People who use a
//! screen reader often list the links of a page, where such text says nothing about where
//! each one goes.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    VagueLinkText,
    "vague-link-text",
    Strict,
    ["accessibility"],
    "the text of a link does not say where it leads"
);

const VAGUE: &[&str] = &[
    "click here",
    "here",
    "click",
    "more",
    "read more",
    "learn more",
    "link",
    "this",
    "this link",
    "more info",
    "more information",
    "details",
    "go",
    "continue",
    "click this",
    "see more",
    "more...",
    "read more...",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, link) in doc.named("a") {
        if !link.bound("href") || link.bound("aria-label") || link.bound("aria-labelledby") || link.templated
        {
            continue;
        }
        let text = doc.text(index).to_lowercase();
        let text = text.trim_end_matches(['.', '!', ':', '»', '›', '>', ' ']);
        if VAGUE.contains(&text) {
            at_tag(cx, &doc, link, format!("the link text \"{text}\" does not say where the link goes"));
        }
    }
}
