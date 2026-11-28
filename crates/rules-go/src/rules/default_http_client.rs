use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, method_call, unparen};

/// `http.Get(url)`: the functions of `net/http` that send a request use
/// `http.DefaultClient`, which has no timeout, so a server that accepts the connection
/// and never answers keeps the call, and the goroutine making it, waiting forever. A
/// client with a `Timeout`, or a request made with a context that has a deadline, bounds
/// the wait.
///
/// Reported are calls of `http.Get`, `http.Head`, `http.Post` and `http.PostForm`, and
/// calls of a method of `http.DefaultClient`, resolved through the imports.
pub(crate) struct DefaultHttpClient(RuleInfo);

impl DefaultHttpClient {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-http-client",
            Tier::Recommended,
            Level::Warning,
            &["bug", "reliability"],
            "a request is sent with the default HTTP client, which never times out",
        ))
    }
}

impl Default for DefaultHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultHttpClient {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let shown = match called(&scopes, call) {
                Some((b"net/http", f @ (b"Get" | b"Head" | b"Post" | b"PostForm"))) => {
                    format!("`http.{}`", String::from_utf8_lossy(f))
                }
                _ => match method_call(call) {
                    Some((client, b"Do" | b"Get" | b"Head" | b"Post" | b"PostForm"))
                        if unparen(client).kind() == SELECTOR_EXPR
                            && scopes.imported(unparen(client)) == Some((b"net/http", b"DefaultClient")) =>
                    {
                        "`http.DefaultClient`".to_owned()
                    }
                    _ => continue,
                },
            };
            cx.report(call, format!("{shown} sends the request without a timeout"))
                .note(
                    "use an `http.Client` with a `Timeout`, or a request with a context that has a deadline",
                )
                .emit();
        }
    }
}
