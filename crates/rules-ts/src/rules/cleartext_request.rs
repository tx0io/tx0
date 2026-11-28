use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{NEW_EXPR, TEMPLATE_EXPR, TEMPLATE_HEAD};

use super::{calls, info};
use crate::syntax::unparen;

/// A request over `http://` or `ws://` travels unencrypted: anyone on the network path
/// can read it and change the answer, including code the page then runs.
///
/// Reported are literal URLs with these schemes passed to `fetch`, to the request methods
/// of `axios`, `got`, `superagent` and Node's `http` module, to `XMLHttpRequest.open`, and
/// to `new WebSocket` and `new EventSource`. A template counts by its first part, as in
/// `` `http://api.example.org/${path}` ``. Addresses that never leave the machine or are
/// reserved for examples and tests, such as `localhost`, `127.0.0.1`, `*.local`, `*.test`
/// and `example.com`, are left alone.
pub(crate) struct CleartextRequest(RuleInfo);

impl CleartextRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "cleartext-request",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-319"],
            "a request is sent to an `http://` or `ws://` address",
        ))
    }
}

impl Default for CleartextRequest {
    fn default() -> Self {
        Self::new()
    }
}

const CLIENTS: [&str; 5] = ["axios", "got", "superagent", "http", "request"];
const METHODS: [&str; 8] = ["get", "post", "put", "patch", "delete", "head", "request", "options"];

impl Rule for CleartextRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = [
            "fetch",
            "get",
            "post",
            "put",
            "patch",
            "delete",
            "head",
            "request",
            "options",
            "open",
            "WebSocket",
            "EventSource",
        ];
        for call in calls::named(cx, &names) {
            let Some(name) = calls::name(call) else { continue };
            let args = calls::args(call);
            let url = match name {
                b"fetch" => args.first(),
                b"WebSocket" | b"EventSource" if call.kind() == NEW_EXPR => args.first(),
                b"open" => {
                    let xhr = calls::receiver(call).and_then(calls::path).is_some_and(|p| {
                        p.last().is_some_and(|n| n.eq_ignore_ascii_case(b"xhr") || n.ends_with(b"Request"))
                    });
                    if xhr { args.get(1) } else { None }
                }
                _ => {
                    let method = std::str::from_utf8(name).is_ok_and(|n| METHODS.contains(&n));
                    let client = calls::receiver(call)
                        .and_then(calls::path)
                        .is_some_and(|p| p.len() == 1 && CLIENTS.iter().any(|c| p[0] == c.as_bytes()));
                    if method && client { args.first() } else { None }
                }
            };
            let Some(url) = url.copied() else { continue };
            if let Some(address) = cleartext(url) {
                cx.report(url, format!("`{address}` is reached without encryption; use https:// or wss://"))
                    .emit();
            }
        }
    }
}

/// The scheme and host of a literal URL that is sent in clear text to a host off the
/// machine, if `url` is one.
fn cleartext(url: SyntaxNode<'_>) -> Option<String> {
    let url = unparen(url);
    let text = match calls::string(url) {
        Some(text) => text,
        None if url.kind() == TEMPLATE_EXPR => {
            let head = url.first_token().filter(|t| t.kind() == TEMPLATE_HEAD)?;
            String::from_utf8_lossy(head.text()).trim_start_matches('`').trim_end_matches("${").to_owned()
        }
        None => return None,
    };
    let lower = text.to_ascii_lowercase();
    let (scheme, rest) = lower.split_once("://")?;
    if scheme != "http" && scheme != "ws" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = if host.starts_with('[') {
        host.split(']').next()?.trim_start_matches('[')
    } else {
        host.split(':').next()?
    };
    if host.is_empty() || local(host) {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

/// Whether a host stays on the machine or is reserved for documentation and tests.
fn local(host: &str) -> bool {
    host == "localhost"
        || host == "::1"
        || host == "0.0.0.0"
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || [".localhost", ".local", ".test", ".example", ".invalid", ".internal"]
            .iter()
            .any(|s| host.ends_with(s))
        || ["example.com", "example.org", "example.net"]
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}
