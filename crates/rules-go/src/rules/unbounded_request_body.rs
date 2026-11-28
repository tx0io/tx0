use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::http::request_param;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, enclosing_function, unparen};

/// `body, err := io.ReadAll(r.Body)`: the client decides how long the body is, so one
/// request of a few gigabytes makes the handler hold all of it in memory. Wrapping the
/// body with `http.MaxBytesReader`, or reading through `io.LimitReader`, caps what is
/// read and lets the handler reject the rest.
///
/// Reported is a call of `io.ReadAll` or `ioutil.ReadAll` whose argument is `r.Body` of a
/// parameter declared as `*http.Request`, in a function that never calls
/// `http.MaxBytesReader` or `io.LimitReader` and does not mention `io.LimitedReader`.
pub(crate) struct UnboundedRequestBody(RuleInfo);

impl UnboundedRequestBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbounded-request-body",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-400"],
            "the whole body of an HTTP request is read into memory without a size limit",
        ))
    }
}

impl Default for UnboundedRequestBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnboundedRequestBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text().contains("ReadAll(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"io" | b"io/ioutil", b"ReadAll"))) {
                continue;
            }
            let [body] = arguments(call)[..] else { continue };
            let body = unparen(body);
            let is_body = body.kind() == SELECTOR_EXPR
                && body.child_token(tx0_go::kind::IDENT).is_some_and(|f| f.text() == b"Body")
                && body.first_child().is_some_and(|r| request_param(&scopes, r));
            if !is_body {
                continue;
            }
            let limited = enclosing_function(call).is_some_and(|f| {
                f.text().windows(13).any(|w| w == b"LimitedReader")
                    || f.descendants().filter(|n| n.kind() == CALL_EXPR).any(|c| {
                        matches!(
                            called(&scopes, c),
                            Some((b"net/http", b"MaxBytesReader") | (b"io", b"LimitReader"))
                        )
                    })
            });
            if !limited {
                cx.report(call, "the request body is read without a size limit")
                    .note("wrap it with `http.MaxBytesReader` first")
                    .emit();
            }
        }
    }
}
