use tx0_php::kind::STATIC_CALL;
use tx0_rule::Context;

use super::report_input;
use crate::syntax::{call_args, calls, method_name, plain_name};

rule! {
    /// `curl_setopt($ch, CURLOPT_URL, $_GET['url'])` or `wp_remote_get($_POST['feed'])`: a
    /// server that fetches an address the request chose can be made to reach internal
    /// services, cloud metadata endpoints or local files. `CURLOPT_URL`, the `wp_remote_`
    /// functions and Laravel's `Http` client are checked; allow known hosts only.
    /// `wp_safe_remote_get` and the like refuse internal addresses and are left alone.
    FetchUrlFromRequest,
    "fetch-url-from-request",
    Default,
    Error,
    ["security", "cwe-918"],
    "the server fetches a URL taken from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("CURLOPT_URL")
        && !cx.text().contains("wp_remote_")
        && !cx.text().contains("Http::")
    {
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
    for call in cx.nodes_of(STATIC_CALL) {
        let http =
            call.first_child().and_then(plain_name).is_some_and(|n| n == "http" || n.ends_with("\\http"));
        let fetch = method_name(call)
            .is_some_and(|m| matches!(m.as_str(), "get" | "post" | "put" | "delete" | "head" | "patch"));
        if http && fetch {
            sinks.extend(call_args(call).next().map(|a| (call, a)));
        }
    }
    for (call, arg) in sinks {
        report_input(cx, call, arg, "the URL the server fetches", "allow only known hosts");
    }
}
