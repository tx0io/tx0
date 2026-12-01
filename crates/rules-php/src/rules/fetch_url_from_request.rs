use tx0_php::kind::{
    BINARY_EXPR, DOT, HEREDOC, INTERPOLATED_STRING, INTERPOLATION, LITERAL, METHOD_CALL, STATIC_CALL,
    STRING_FRAGMENT,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxNode};

use super::report_input;
use crate::syntax::{call_args, calls, method_name, plain_name, string_value, unparen};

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

/// The part of a URL built by concatenation or interpolation that decides its host: the
/// first part, or the one after a literal scheme such as `'https://'`. `None` when the
/// code writes the host as text, as in `"https://api.example.com/items/$id"`, where input
/// only reaches the path.
fn leading(url: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut parts = Vec::new();
    flatten(url, &mut parts);
    for part in parts {
        match part {
            Part::Text(text) => {
                let host_written =
                    text.windows(3).position(|w| w == b"://").is_none_or(|i| text[i + 3..].contains(&b'/'));
                if host_written {
                    return None;
                }
            }
            Part::Value(node) => return Some(node),
        }
    }
    None
}

enum Part<'a> {
    Text(Vec<u8>),
    Value(SyntaxNode<'a>),
}

/// The parts of a URL in text order, without recursion, since a long chain of `.` is a
/// deep tree.
fn flatten<'a>(url: SyntaxNode<'a>, out: &mut Vec<Part<'a>>) {
    let mut stack = vec![url];
    while let Some(node) = stack.pop() {
        let node = unparen(node);
        match node.kind() {
            BINARY_EXPR if node.child_tokens().next().is_some_and(|t| t.kind() == DOT) => {
                let children: Vec<_> = node.children().collect();
                stack.extend(children.into_iter().rev());
            }
            INTERPOLATED_STRING | HEREDOC => {
                for element in node.elements() {
                    match element {
                        Element::Token(t) if t.kind() == STRING_FRAGMENT => {
                            out.push(Part::Text(t.text().to_vec()));
                        }
                        Element::Node(n) => {
                            let inner = if n.kind() == INTERPOLATION { n.first_child() } else { Some(n) };
                            out.extend(inner.map(Part::Value));
                        }
                        Element::Token(_) => {}
                    }
                }
            }
            LITERAL => out.push(Part::Text(string_value(node).unwrap_or_default().into_bytes())),
            _ => out.push(Part::Value(node)),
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
        let Some(arg) = leading(arg) else { continue };
        report_input(cx, call, arg, "the URL the server fetches", "allow only known hosts");
    }
}
