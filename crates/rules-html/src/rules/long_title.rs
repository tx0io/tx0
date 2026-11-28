//! A page title longer than search engines show, which cuts it off in results. The limit
//! is the parameter `max`, 60 characters by default.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LongTitle,
    "long-title",
    Strict,
    ["seo"],
    "the title of a page is longer than the configured maximum",
    [("max", 60, "the most characters a title may have")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let doc = Doc::of(cx);
    for (index, title) in doc.named("title") {
        if title.foreign || !doc.whole {
            continue;
        }
        let text = doc.text(index);
        let length = text.chars().count();
        if length > max && !crate::doc::has_template_code(&text) {
            at_tag(
                cx,
                &doc,
                title,
                format!("the title has {length} characters; search results show about {max}"),
            );
        }
    }
}
