use tx0_rule::Context;

use super::report_input;
use crate::syntax::calls;

rule! {
    /// `session_id($_GET['sid'])`: a session id chosen by the request lets an attacker
    /// hand a victim a link with an id the attacker knows, and use the session once the
    /// victim logs in. Let PHP make the id, and call `session_regenerate_id` on login.
    SessionIdFromRequest,
    "session-id-from-request",
    Recommended,
    Warning,
    ["security", "cwe-384"],
    "the session id is set from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("session_id") {
        return;
    }
    let sinks: Vec<_> =
        calls(cx).filter(|c| c.name() == "session_id").filter_map(|c| Some((c.node, c.arg(0)?))).collect();
    for (call, arg) in sinks {
        report_input(cx, call, arg, "the session id", "let PHP choose the id and regenerate it on login");
    }
}
