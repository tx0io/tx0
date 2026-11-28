use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, sinks};

/// `http.Get(r.URL.Query().Get("url"))`: a server that fetches whatever address a request
/// names can be made to reach hosts that only it can see, such as cloud metadata services
/// or internal administration pages, and to send the answers back. Addresses are checked
/// against the hosts the feature needs.
///
/// The address must be a request value of the handler, as described for the request
/// values of the pack, given to `http.Get`, `http.Head`, `http.Post`, `http.PostForm`,
/// `http.NewRequest` or `http.NewRequestWithContext`, that the function does not check in
/// a condition.
pub(crate) struct RequestUrlFetched(RuleInfo);

impl RequestUrlFetched {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-url-fetched",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-918"],
            "a server sends a request to an address taken from an incoming request without a check",
        ))
    }
}

impl Default for RequestUrlFetched {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8], Arg); 6] = [
    (b"net/http", b"Get", Arg::At(0)),
    (b"net/http", b"Head", Arg::At(0)),
    (b"net/http", b"Post", Arg::At(0)),
    (b"net/http", b"PostForm", Arg::At(0)),
    (b"net/http", b"NewRequest", Arg::At(1)),
    (b"net/http", b"NewRequestWithContext", Arg::At(2)),
];

impl Rule for RequestUrlFetched {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (arg, function) in sinks(cx, &FUNCTIONS) {
            cx.report(arg, format!("`{function}` is given an address taken from the request"))
                .note("check the host against the ones the feature needs before fetching")
                .emit();
        }
    }
}
