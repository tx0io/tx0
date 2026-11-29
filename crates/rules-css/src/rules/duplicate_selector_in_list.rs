//! A selector list that names the same selector twice, as `a, b, a`.

use tx0_css::kind::{SELECTOR, SELECTOR_LIST};
use tx0_rule::Context;

use crate::syntax::collapsed;

declare!(
    DuplicateSelectorInList,
    "duplicate-selector-in-list",
    Recommended,
    ["smell"],
    "a selector list repeats a selector"
);

fn check(cx: &mut Context<'_>) {
    let lists: Vec<_> = cx.nodes_of(SELECTOR_LIST).collect();
    for list in lists {
        let mut seen: Vec<String> = Vec::new();
        for selector in list.children().filter(|c| c.kind() == SELECTOR) {
            let text = collapsed(selector);
            if seen.contains(&text) {
                cx.report(selector, format!("`{text}` is in the list already")).emit();
            } else {
                seen.push(text);
            }
        }
    }
}
