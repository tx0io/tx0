use tx0_php::kind::INDEX_EXPR;
use tx0_rule::Context;

use crate::syntax::{string_value, variable_name};

rule! {
    /// `$_SERVER['HTTP_X_FORWARDED_FOR']`: the header is whatever the client sent unless a
    /// proxy you control replaced it, so an address read from it can be forged to get
    /// around rate limits, bans or address checks. Use `REMOTE_ADDR`, or trust the header
    /// only from known proxies.
    ForwardedIpTrusted,
    "forwarded-ip-trusted",
    Strict,
    Warning,
    ["security", "cwe-348"],
    "a client address is read from a header the client controls",
}

const HEADERS: [&str; 4] = ["HTTP_X_FORWARDED_FOR", "HTTP_CLIENT_IP", "HTTP_X_REAL_IP", "HTTP_FORWARDED"];

fn check(cx: &mut Context<'_>) {
    if !HEADERS.iter().any(|h| cx.text().contains(h)) {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(INDEX_EXPR)
        .filter(|i| i.first_child().and_then(variable_name) == Some("_SERVER"))
        .filter_map(|i| Some((i, i.children().nth(1).and_then(string_value)?)))
        .filter(|(_, key)| HEADERS.contains(&key.as_str()))
        .collect();
    for (node, key) in found {
        cx.report(node, format!("`{key}` is set by the client"))
            .note("use `REMOTE_ADDR`, or read the header only behind a known proxy")
            .emit();
    }
}
