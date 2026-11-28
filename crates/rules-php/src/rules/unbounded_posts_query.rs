use tx0_php::kind::ARRAY_ELEMENT;
use tx0_rule::Context;

use crate::syntax::{int_value, literal_keyword, string_value};

rule! {
    /// `'posts_per_page' => -1` or `'nopaging' => true`: the query loads every matching
    /// post at once, which is fast with ten posts and takes the site down with a hundred
    /// thousand. Page through the results or set a limit that fits the page.
    UnboundedPostsQuery,
    "unbounded-posts-query",
    Strict,
    Note,
    ["performance"],
    "a WordPress query loads all matching posts without a limit",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("posts_per_page")
        && !cx.text().contains("numberposts")
        && !cx.text().contains("nopaging")
    {
        return;
    }
    let mut found = Vec::new();
    for element in cx.nodes_of(ARRAY_ELEMENT) {
        let mut parts = element.children();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
        let key = string_value(key);
        let unbounded = match key.as_deref() {
            Some("posts_per_page" | "numberposts" | "posts_per_archive_page") => int_value(value) == Some(-1),
            Some("nopaging") => literal_keyword(value) == Some(tx0_php::kind::TRUE_KW),
            _ => false,
        };
        if unbounded {
            found.push(element);
        }
    }
    for element in found {
        cx.report(element, "this query loads all matching posts")
            .note("page through the results or set a limit")
            .emit();
    }
}
