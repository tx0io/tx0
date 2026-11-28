use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `query_posts('cat=3')`: the function replaces the main query of `WordPress` after it ran,
    /// so the posts are queried twice, pagination and conditional tags describe the wrong
    /// query, and later code sees the replaced one. `WP_Query` for a secondary loop, or
    /// the `pre_get_posts` hook to change the main query, do it properly.
    MainQueryReplaced,
    "main-query-replaced",
    Recommended,
    Warning,
    ["bug", "performance"],
    "the main WordPress query is replaced with `query_posts`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("query_posts") {
        return;
    }
    let found: Vec<_> = calls(cx).filter(|c| c.name() == "query_posts").map(|c| c.node).collect();
    for node in found {
        cx.report(node, "`query_posts` replaces the main query after it ran")
            .note("use `new WP_Query(...)` or the `pre_get_posts` hook")
            .emit();
    }
}
