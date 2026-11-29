use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::report_input;
use crate::syntax::{calls, string_value};

rule! {
    /// `header('Access-Control-Allow-Origin: ' . $_SERVER['HTTP_ORIGIN'])`: echoing the
    /// origin of the request allows every site, and with credentials allowed, any page
    /// can read the user's data through their browser. Compare the origin with a list of
    /// allowed ones first.
    CorsOriginFromRequest,
    "cors-origin-from-request",
    Default,
    Error,
    ["security", "cwe-942"],
    "the allowed CORS origin is copied from the request",
}

/// Whether a header starts with `Access-Control-Allow-Origin`.
fn origin_header(header: SyntaxNode<'_>) -> bool {
    let mut first = header;
    while matches!(first.kind(), BINARY_EXPR | INTERPOLATED_STRING) {
        let Some(next) = first.first_child() else { break };
        first = next;
    }
    let text = string_value(first).unwrap_or_else(|| String::from_utf8_lossy(first.text()).into_owned());
    text.trim_start_matches(['"', '\'']).to_ascii_lowercase().starts_with("access-control-allow-origin")
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("Access-Control-Allow-Origin")
        && !cx.text().contains("access-control-allow-origin")
    {
        return;
    }
    let sinks: Vec<_> = calls(cx)
        .filter(|c| c.name() == "header")
        .filter_map(|c| Some((c.node, c.arg(0).filter(|h| origin_header(*h))?)))
        .collect();
    for (call, header) in sinks {
        report_input(
            cx,
            call,
            header,
            "the allowed CORS origin",
            "compare the origin with a list of allowed ones",
        );
    }
}
