use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value, unparen};

rule! {
    /// `register_rest_route('shop/v1', '/orders', ['callback' => ...])` without a
    /// `permission_callback`: the endpoint answers anyone who calls it, and `WordPress` warns
    /// about the registration since 5.5. Endpoints meant to be public say so with
    /// `'permission_callback' => '__return_true'`.
    RestRouteWithoutPermission,
    "rest-route-without-permission",
    Default,
    Error,
    ["security", "cwe-862"],
    "a REST route is registered without a permission check",
}

/// Whether an array of route options, or a list of them, names a permission callback
/// in each.
fn has_permission(options: SyntaxNode<'_>) -> bool {
    let elements: Vec<_> = options.children().filter(|e| e.kind() == ARRAY_ELEMENT).collect();
    // A list of endpoints, beside keys such as `schema` for the route: each endpoint must
    // have one.
    let endpoints: Vec<_> = elements
        .iter()
        .filter(|e| e.children().count() == 1)
        .filter_map(|e| e.first_child().map(unparen))
        .filter(|v| v.kind() == ARRAY_EXPR)
        .collect();
    if !endpoints.is_empty() {
        return endpoints.into_iter().all(has_permission);
    }
    elements
        .iter()
        .any(|e| e.first_child().and_then(string_value).is_some_and(|k| k == "permission_callback"))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("register_rest_route") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "register_rest_route")
        .filter(|c| c.arg(2).map(unparen).is_some_and(|o| o.kind() == ARRAY_EXPR && !has_permission(o)))
        .map(|c| c.node.first_child().unwrap_or(c.node))
        .collect();
    for node in found {
        cx.report(node, "this REST route has no `permission_callback`")
            .note("check the user's capabilities, or pass `__return_true` for a public endpoint")
            .emit();
    }
}
