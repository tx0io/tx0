use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `http.Get("http://api.partner.net/v1/orders")`: plain HTTP sends the request and the
/// answer readable to every network in between, which can read them, change them, or
/// answer in the server's place. HTTPS protects both, and is available for almost every
/// service.
///
/// Reported are constant URLs with the scheme `http`, `ftp` or `telnet` given to
/// `http.Get`, `http.Head`, `http.Post`, `http.PostForm`, `http.NewRequest` or
/// `http.NewRequestWithContext`, resolved through the imports, unless the host is
/// `localhost`, a loopback address, or a name under `example.com`, `example.org`,
/// `example.net`, `.local`, `.internal`, `.test`, `.svc` or `.localhost`. Internal services
/// without TLS are common, so the rule is strict.
pub(crate) struct UnencryptedRequest(RuleInfo);

impl UnencryptedRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "unencrypted-request",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-319"],
            "a request is sent to a fixed URL over an unencrypted protocol",
        ))
    }
}

impl Default for UnencryptedRequest {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], usize); 6] = [
    (b"Get", 0),
    (b"Head", 0),
    (b"Post", 0),
    (b"PostForm", 0),
    (b"NewRequest", 1),
    (b"NewRequestWithContext", 2),
];

impl Rule for UnencryptedRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"net/http", function)) = called(&scopes, call) else { continue };
            let Some(&(_, at)) = FUNCTIONS.iter().find(|(f, _)| *f == function) else { continue };
            let Some(url) = arguments(call).get(at).copied() else { continue };
            let Some(value) = scopes.constant_string(url) else { continue };
            let Some(scheme) = cleartext(&String::from_utf8_lossy(&value)) else { continue };
            cx.report(
                url,
                format!("the request goes over `{scheme}`, which anyone on the way can read and change"),
            )
            .note("use `https`")
            .emit();
        }
    }
}

/// The scheme of a URL with a clear-text scheme and a host that is not local.
fn cleartext(url: &str) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    let (scheme, rest) = ["http", "ftp", "telnet"]
        .into_iter()
        .find_map(|s| lower.strip_prefix(s).and_then(|r| r.strip_prefix("://")).map(|r| (s, r)))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = if host.starts_with('[') { host } else { host.split(':').next().unwrap_or_default() };
    let local = host.is_empty()
        || host == "localhost"
        || host.starts_with("127.")
        || host.starts_with("[::1]")
        || host == "0.0.0.0"
        || ["example.com", "example.org", "example.net"]
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")))
        || [".local", ".internal", ".test", ".localhost", ".svc", ".cluster.local"]
            .iter()
            .any(|s| host.ends_with(s));
    (!local).then_some(scheme)
}
