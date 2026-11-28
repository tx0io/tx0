use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::string_constant;

/// The Fetch standard forbids a body on GET and HEAD requests: `fetch(url, { body })`
/// without a method, which defaults to GET, rejects with a `TypeError` before anything is
/// sent.
///
/// Reported are `fetch` calls and `new Request` expressions whose options object has a
/// `body` and a `method` of `GET` or `HEAD` or none.
pub(crate) struct GetRequestWithBody(RuleInfo);

impl GetRequestWithBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "get-request-with-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`fetch` or `Request` is given a body for a GET or HEAD request, which throws",
        ))
    }
}

impl Default for GetRequestWithBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetRequestWithBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("body") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let fetch = (call.kind() == CALL_EXPR && target.text() == b"fetch")
                || (call.kind() == NEW_EXPR && target.text() == b"Request");
            if !fetch {
                continue;
            }
            let Some(options) = calls::args(call).get(1).copied() else { continue };
            if options.kind() != tx0_ts::kind::OBJECT_EXPR
                || options.children().any(|c| c.kind() == SPREAD_ELEMENT)
                || calls::property(options, "body").is_none()
            {
                continue;
            }
            let method = match calls::property(options, "method") {
                None => Some("GET".to_owned()),
                Some(m) => string_constant(m).map(|s| s.to_ascii_uppercase()),
            };
            if let Some(method) = method.filter(|m| m == "GET" || m == "HEAD") {
                cx.report(options, format!("a {method} request cannot have a body, so this throws")).emit();
            }
        }
    }
}
