use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARROW_FUNCTION, BINARY_EXPR, CALL_EXPR, FUNCTION_EXPR, IF_STMT, OBJECT_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant, enclosing_function, operation, unparen};

/// `cors({ origin: true, credentials: true })`: the server answers every site with its own
/// origin in `Access-Control-Allow-Origin` and allows credentials, so a page on any site can
/// send requests with the user's cookies and read the answers, as if it were the site
/// itself (CWE-942). A list of the origins that may do this keeps the others out.
///
/// Reported are object literals with `credentials: true` whose `origin` is `true` or a
/// function that only calls back with `(null, true)`, as the `cors` package, Socket.IO and
/// other servers take them, and `Access-Control-Allow-Origin` set with `setHeader`,
/// `header` or `set` to the `origin` header of the request, in a function that also sets
/// `Access-Control-Allow-Credentials` and never compares, looks up or tests the origin.
pub(crate) struct CorsReflectsOriginWithCredentials(RuleInfo);

impl CorsReflectsOriginWithCredentials {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-reflects-origin-with-credentials",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-942"],
            "CORS allows credentials for whatever origin asks, so any site can act with the user's cookies",
        ))
    }
}

impl Default for CorsReflectsOriginWithCredentials {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an `origin` option allows every origin: `true`, or a function whose body only
/// calls back with `null` and `true`.
fn allows_all(origin: SyntaxNode<'_>) -> bool {
    let origin = unparen(origin);
    if constant(origin) == Some(Constant::Bool(true)) {
        return true;
    }
    if origin.kind() != ARROW_FUNCTION && origin.kind() != FUNCTION_EXPR {
        return false;
    }
    let calls: Vec<_> = origin.descendants().filter(|n| n.kind() == CALL_EXPR).collect();
    let [call] = calls.as_slice() else { return false };
    let args = calls::args(*call);
    args.len() == 2
        && constant(args[0]) == Some(Constant::Null)
        && constant(args[1]) == Some(Constant::Bool(true))
        && !origin.descendants().any(|n| n.kind() == IF_STMT || n.kind() == BINARY_EXPR)
}

/// Whether an expression reads the `origin` header of a request: `req.headers.origin`,
/// `req.header("origin")` or `req.get("Origin")`.
fn request_origin(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if let Some(path) = calls::path(expr) {
        return path.len() == 3
            && matches!(path[0], b"req" | b"request" | b"ctx")
            && path[1] == b"headers"
            && path[2].eq_ignore_ascii_case(b"origin");
    }
    expr.kind() == CALL_EXPR
        && matches!(calls::name(expr), Some(b"header" | b"get"))
        && calls::args(expr)
            .first()
            .and_then(|a| calls::string(*a))
            .is_some_and(|s| s.eq_ignore_ascii_case("origin"))
}

const HEADER_SETTERS: &[&str] = &["setHeader", "header", "set"];

/// Whether a function looks at the origin besides echoing it: a comparison, a test or a
/// lookup that mentions it.
fn checks_origin(function: SyntaxNode<'_>) -> bool {
    function.descendants().any(|n| {
        let mentions = || String::from_utf8_lossy(n.text()).to_ascii_lowercase().contains("origin");
        if n.kind() == BINARY_EXPR {
            return operation(n).is_some_and(|o| matches!(o.operator, "===" | "!==" | "==" | "!="))
                && mentions();
        }
        n.kind() == CALL_EXPR
            && matches!(
                calls::name(n),
                Some(
                    b"includes"
                        | b"indexOf"
                        | b"test"
                        | b"has"
                        | b"match"
                        | b"some"
                        | b"find"
                        | b"endsWith"
                        | b"startsWith"
                )
            )
            && mentions()
    })
}

impl Rule for CorsReflectsOriginWithCredentials {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[OBJECT_EXPR, CALL_EXPR]).text(&["redentials"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() {
            return;
        }
        let mut found = Vec::new();
        for object in cx.nodes_of(OBJECT_EXPR) {
            let Some(credentials) = calls::property(object, "credentials") else { continue };
            if constant(credentials) != Some(Constant::Bool(true)) {
                continue;
            }
            if let Some(origin) = calls::property(object, "origin").filter(|o| allows_all(*o)) {
                found.push((origin, "this `origin` accepts every site while `credentials` is `true`"));
            }
        }
        for call in calls::named(cx, HEADER_SETTERS) {
            let args = calls::args(call);
            let (Some(header), Some(value)) = (args.first().and_then(|h| calls::string(*h)), args.get(1))
            else {
                continue;
            };
            if !header.eq_ignore_ascii_case("access-control-allow-origin") || !request_origin(*value) {
                continue;
            }
            let Some(function) = enclosing_function(call) else { continue };
            let credentials = function.descendants().filter(|n| n.kind() == CALL_EXPR).any(|c| {
                HEADER_SETTERS.iter().any(|s| calls::name(c) == Some(s.as_bytes()))
                    && calls::args(c)
                        .first()
                        .and_then(|h| calls::string(*h))
                        .is_some_and(|h| h.eq_ignore_ascii_case("access-control-allow-credentials"))
            });
            if credentials && !checks_origin(function) {
                found
                    .push((*value, "the request's own origin is allowed back while credentials are allowed"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).note("allow credentials only for a list of known origins").emit();
        }
    }
}
