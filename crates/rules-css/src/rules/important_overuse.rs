//! A stylesheet with more `!important` than the parameter `max`, 10 by default. Many of
//! them are a sign that the cascade is being fought rather than used.

use tx0_css::kind::IMPORTANT;
use tx0_rule::Context;

declare!(
    ImportantOveruse,
    "important-overuse",
    Strict,
    ["maintainability"],
    "a stylesheet marks more declarations important than the configured maximum",
    [("max", 10, "the most important declarations a file may have")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let all: Vec<_> = cx.nodes_of(IMPORTANT).collect();
    if all.len() > max {
        let count = all.len();
        cx.report(all[max], format!("the stylesheet has {count} `!important` declarations, more than {max}"))
            .emit();
    }
}
