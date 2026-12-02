use tx0_php::kind::{METHOD_CALL, STATIC_CALL};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::report_input;
use crate::syntax::{call_args, calls, method_name, plain_name};

rule! {
    /// `curl_setopt($ch, CURLOPT_URL, $_GET['url'])` or `wp_remote_get($_POST['feed'])`: a
    /// server that fetches an address the request chose can be made to reach internal
    /// services, cloud metadata endpoints or local files. `CURLOPT_URL`, the `wp_remote_`
    /// functions and Laravel's `Http` client, also at the end of a chain such as
    /// `Http::withToken($t)->get(...)`, are checked; allow known hosts only.
    /// `wp_safe_remote_get` and the like refuse internal addresses and are left alone, and
    /// so is input that only reaches the path of a URL whose host the code writes.
    FetchUrlFromRequest,
    "fetch-url-from-request",
    Default,
    Error,
    ["security", "cwe-918"],
    "the server fetches a URL taken from request input",
}

/// Whether a call is made on Laravel's `Http` client, `Http::get(...)`, or at the end of a
/// chain that starts there, `Http::withToken($t)->get(...)`.
fn on_http(call: SyntaxNode<'_>) -> bool {
    let mut current = call;
    loop {
        match current.kind() {
            METHOD_CALL => match current.first_child() {
                Some(receiver) => current = receiver,
                None => return false,
            },
            STATIC_CALL => {
                return current
                    .first_child()
                    .and_then(plain_name)
                    .is_some_and(|n| n == "http" || n.ends_with("\\http"));
            }
            _ => return false,
        }
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("CURLOPT_URL") && !cx.text_has("wp_remote_") && !cx.text_has("Http::") {
        return;
    }
    let mut sinks = Vec::new();
    for call in calls(cx) {
        match call.name() {
            "curl_setopt" if call.arg(1).and_then(plain_name).is_some_and(|n| n == "curlopt_url") => {
                sinks.extend(call.arg(2).map(|a| (call.node, a)));
            }
            "wp_remote_get" | "wp_remote_post" | "wp_remote_head" | "wp_remote_request" => {
                sinks.extend(call.arg(0).map(|a| (call.node, a)));
            }
            _ => {}
        }
    }
    let methods: Vec<_> = [STATIC_CALL, METHOD_CALL].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
    for call in methods {
        let fetch = method_name(call)
            .is_some_and(|m| matches!(m.as_str(), "get" | "post" | "put" | "delete" | "head" | "patch"));
        if fetch && on_http(call) {
            sinks.extend(call_args(call).next().map(|a| (call, a)));
        }
    }
    for (call, arg) in sinks {
        let Some(arg) = crate::urls::deciding_host(arg, &|n| crate::taint::input(cx, n).is_some()) else {
            continue;
        };
        report_input(cx, call, arg, "the URL the server fetches", "allow only known hosts");
    }
}
