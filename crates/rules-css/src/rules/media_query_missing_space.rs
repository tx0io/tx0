//! A media query with `and(` or `not(` without a space, as
//! `screen and(max-width: 600px)`. CSS reads `and(` as a function, the query is invalid,
//! and the rules inside never apply.

use tx0_css::kind::{AT_RULE, FUNCTION, PRELUDE};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, function_name};

declare!(
    MediaQueryMissingSpace,
    "media-query-missing-space",
    Recommended,
    ["bug"],
    "a media query writes a keyword directly before a parenthesis"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(AT_RULE)
        .filter(|r| matches!(at_rule_name(*r).as_str(), "media" | "supports" | "container" | "import"))
        .filter_map(|r| r.child(PRELUDE))
        .flat_map(|p| {
            p.descendants()
                .filter(|n| {
                    n.kind() == FUNCTION && matches!(function_name(*n).as_str(), "and" | "or" | "not")
                })
                .collect::<Vec<_>>()
        })
        .collect();
    for function in found {
        let name = function_name(function);
        cx.report(function, format!("`{name}(` is read as a function; put a space after `{name}`")).emit();
    }
}
