//! A top-level SCSS rule whose selector uses `&`. There is no parent at the top level;
//! Sass stops with an error.

use tx0_css::Dialect;
use tx0_css::kind::{AMP, RULE, SELECTOR_LIST};
use tx0_rule::Context;

use crate::syntax::{dialect, top_level};

declare!(
    ParentSelectorAtRoot,
    "parent-selector-at-root",
    Default,
    ["bug"],
    "a top-level SCSS rule refers to a parent selector"
);

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::SCSS {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(RULE)
        .filter(|r| top_level(*r))
        .filter_map(|r| r.child(SELECTOR_LIST))
        .filter(|s| s.tokens().any(|t| t.kind() == AMP))
        .collect();
    for selectors in found {
        cx.report(selectors, "`&` at the top level has no parent to refer to").emit();
    }
}
