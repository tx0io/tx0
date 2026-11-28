use tx0_php::kind::*;
use tx0_rule::Context;

use super::report_input;

rule! {
    /// `$controller->$action()` with `$action` from the request: the sender chooses which
    /// method runs, private helpers and dangerous methods included. Map the input to the
    /// methods that may be called.
    MethodFromRequest,
    "method-from-request",
    Default,
    Error,
    ["security", "cwe-470"],
    "a method to call is chosen by request input",
}

fn check(cx: &mut Context<'_>) {
    let mut sinks = Vec::new();
    for call in cx.nodes_of(METHOD_CALL).chain(cx.nodes_of(STATIC_CALL)) {
        // The member between the receiver and the arguments: a variable or `{expr}`.
        let member = call.children().nth(1).filter(|m| matches!(m.kind(), VARIABLE | MEMBER_EXPR));
        if let Some(member) = member {
            let expr = if member.kind() == MEMBER_EXPR { member.first_child() } else { Some(member) };
            sinks.extend(expr.map(|e| (call, e)));
        }
    }
    for (call, name) in sinks {
        report_input(cx, call, name, "the method name", "map the input to the methods that may be called");
    }
}
