//! `!important` in a keyframe of `@keyframes`. Browsers ignore declarations marked so
//! there, so the property is not animated.

use tx0_css::kind::{DECLARATION, IMPORTANT};
use tx0_rule::Context;

use crate::syntax::{Decl, enclosing_at_rule};

declare!(
    ImportantInKeyframes,
    "important-in-keyframes",
    Default,
    ["bug"],
    "a declaration in a keyframe is marked important and ignored"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| d.important() && enclosing_at_rule(d.node).is_some_and(|a| a.ends_with("keyframes")))
        .filter_map(|d| d.value.and_then(|v| v.children().find(|c| c.kind() == IMPORTANT)))
        .collect();
    for important in found {
        cx.report(important, "declarations marked `!important` in keyframes are ignored").emit();
    }
}
