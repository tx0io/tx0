use tx0_rule::Context;
use tx0_rust::kind::{LET_STMT, METHOD_CALL_EXPR, PARAM};
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// A cookie without the `Secure` attribute is also sent over plain HTTP, where anyone
    /// on the network can read it (CWE-614); one without `HttpOnly` can be read by scripts
    /// on the page, so a cross-site scripting flaw can steal the session (CWE-1004).
    /// Session and authentication cookies need both; a cookie that a page script must read
    /// on purpose is the exception.
    ///
    /// Reported where a cookie builder or setter turns one of the attributes off with a
    /// literal `false`, on a chain that starts at a `Cookie` type or on a local declared as
    /// a cookie.
    CookieWithoutProtection, "cookie-without-protection", Strict, Warning, ["security", "cwe-614"],
    "a cookie is built with its `Secure` or `HttpOnly` attribute turned off"
}

impl CookieWithoutProtection {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("Cookie") || !cx.text_has("false") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            let attribute = match text(m.name) {
                "secure" | "set_secure" => "Secure",
                "http_only" | "set_http_only" => "HttpOnly",
                _ => continue,
            };
            let Some(arg) = m.arguments().next().filter(|_| m.arg_count() == 1) else { continue };
            let off = bool_literal(arg) == Some(false)
                || Call::of(unparen(arg)).is_some_and(|c| {
                    c.path().as_deref() == Some("Some")
                        && c.arguments().next().and_then(bool_literal) == Some(false)
                });
            if off && is_cookie(cx, &scopes, m.receiver) && !in_test(cx, call) {
                report_at(cx, m.name, format!("the cookie's `{attribute}` attribute is turned off"))
                    .note(format!("set `{attribute}` on cookies that carry a session or other secrets"))
                    .emit();
            }
        }
    }
}

/// Whether a receiver is a cookie or its builder: a chain that starts with a call of a path
/// naming a `Cookie` type, or a local whose `let` or parameter names one.
fn is_cookie(cx: &Context<'_>, scopes: &Scopes, receiver: SyntaxNode<'_>) -> bool {
    let root = chain_root(receiver);
    if let Some(call) = Call::of(root) {
        return call.path().is_some_and(|p| p.split("::").any(|s| s.starts_with("Cookie")));
    }
    let Some(binding) = scopes.binding_of(root) else { return false };
    let decl = cx.tree().node(binding.decl);
    decl.ancestors()
        .find(|a| matches!(a.kind(), LET_STMT | PARAM))
        .is_some_and(|d| cx.text_of(d).contains("Cookie"))
}
