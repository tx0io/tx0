//! A selector with an id, such as `#header`. Ids are far more specific than classes, so
//! the rule is hard to override and cannot be reused.

use tx0_css::kind::{HASH, SELECTOR};
use tx0_rule::Context;

declare!(IdSelector, "id-selector", Strict, ["maintainability"], "a selector uses an id");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> =
        cx.nodes_of(SELECTOR).filter(|s| s.child_tokens().any(|t| t.kind() == HASH)).collect();
    for selector in found {
        cx.report(selector, "the id makes the selector hard to override; use a class").emit();
    }
}
