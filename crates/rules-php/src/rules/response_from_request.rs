use tx0_php::kind::NEW_EXPR;
use tx0_rule::Context;

use super::report_input;
use crate::syntax::{call_args, calls, plain_name};

rule! {
    /// `new Response('Hello ' . $request->get('name'))` or `response($request->input('q'))`:
    /// a response body built from request input is HTML by default, so the sender can put
    /// scripts into the page. Render a template that escapes, or escape with
    /// `htmlspecialchars`.
    ResponseFromRequest,
    "response-from-request",
    Default,
    Error,
    ["security", "cwe-79"],
    "a response body is built from request input without escaping",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("Response(") && !cx.text().contains("response(") {
        return;
    }
    let mut sinks = Vec::new();
    for new in cx.nodes_of(NEW_EXPR) {
        let response = new
            .first_child()
            .and_then(plain_name)
            .is_some_and(|n| n == "response" || n.ends_with("\\response"));
        if response {
            sinks.extend(call_args(new).next().map(|a| (new, a)));
        }
    }
    for call in calls(cx).filter(|c| c.name() == "response") {
        sinks.extend(call.arg(0).map(|a| (call.node, a)));
    }
    for (node, body) in sinks {
        report_input(
            cx,
            node,
            body,
            "the response body",
            "render it through an escaping template or `htmlspecialchars`",
        );
    }
}
