use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, CLASS_TYPE, FIELD_ACCESS, LAMBDA_EXPR, LITERAL, METHOD_DECL, NAME, PARAM, PARAM_LIST, RETURN_STMT,
    TRUE_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, name_of, news_of};
use crate::syntax::unparen;

/// A hostname verifier that returns `true` for every host lets a server present the
/// certificate of any other site, so the check that the certificate belongs to the host the
/// client meant to reach is gone.
///
/// Reported: a method `verify(String, SSLSession)` that only returns `true`, a lambda
/// `(host, session) -> true` passed to `setHostnameVerifier` or `setDefaultHostnameVerifier`,
/// and the ready-made verifiers that accept everything, `NoopHostnameVerifier` and
/// `ALLOW_ALL_HOSTNAME_VERIFIER`.
pub(crate) struct HostnameUnchecked(RuleInfo);

impl HostnameUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "hostname-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-297"],
            "a hostname verifier accepts every host",
        ))
    }
}

impl Default for HostnameUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HostnameUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if name_of(method) != Some("verify") {
                continue;
            }
            let params =
                method.child(PARAM_LIST).map_or(0, |p| p.children().filter(|c| c.kind() == PARAM).count());
            let session = method.child(PARAM_LIST).is_some_and(|p| {
                p.descendants().any(|d| {
                    d.kind() == CLASS_TYPE && d.last_token().is_some_and(|t| t.text() == b"SSLSession")
                })
            });
            if name_of(method) == Some("verify")
                && params == 2
                && session
                && method.child(BLOCK).is_some_and(returns_true)
            {
                found.push(method.child(NAME).unwrap_or(method));
            }
        }
        for (_, call) in
            calls_named(cx, &["setHostnameVerifier", "setDefaultHostnameVerifier", "hostnameVerifier"])
        {
            for arg in call.arguments() {
                let arg = unparen(arg);
                if arg.kind() == LAMBDA_EXPR && lambda_returns_true(arg) {
                    found.push(arg);
                }
            }
        }
        for expr in news_of(cx, &["NoopHostnameVerifier", "AllowAllHostnameVerifier"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if class.is_some_and(|c| {
                c.text() == b"NoopHostnameVerifier" || c.text() == b"AllowAllHostnameVerifier"
            }) {
                found.push(expr);
            }
        }
        for access in cx.nodes_of(FIELD_ACCESS) {
            let name = access.last_token().map(tx0_syntax::SyntaxToken::text);
            let noop = name == Some(b"ALLOW_ALL_HOSTNAME_VERIFIER")
                || (name == Some(b"INSTANCE")
                    && access
                        .first_child()
                        .and_then(tx0_syntax::SyntaxNode::last_token)
                        .is_some_and(|t| t.text() == b"NoopHostnameVerifier"));
            if noop {
                found.push(access);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        found.dedup();
        for node in found {
            cx.report(node, "this hostname verifier accepts every host")
                .note("without the check, a valid certificate for any site is accepted for this one")
                .emit();
        }
    }
}

/// Whether a lambda with two parameters has `true` as its value, directly or as the only
/// statement of its block.
fn lambda_returns_true(lambda: SyntaxNode<'_>) -> bool {
    let params = lambda.child(PARAM_LIST).map_or(0, |p| p.children().count());
    let Some(body) = lambda.children().last() else { return false };
    params == 2 && (is_true(body) || (body.kind() == BLOCK && returns_true(body)))
}

fn returns_true(block: SyntaxNode<'_>) -> bool {
    let mut statements = block.children();
    let only = statements.next();
    statements.next().is_none()
        && only.is_some_and(|s| s.kind() == RETURN_STMT && s.first_child().is_some_and(is_true))
}

fn is_true(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == TRUE_KW)
}
