use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, CLASS_TYPE, FIELD_ACCESS, LAMBDA_EXPR, LITERAL, METHOD_DECL, NAME, PARAM_LIST, RETURN_STMT,
    TRUE_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::news_of;
use crate::decl::{body, is_method};
use crate::syntax::{calls_named, unparen};

/// A `checkServerTrusted` that returns without throwing accepts every certificate, and a
/// `verify` of a `HostnameVerifier` that returns `true` accepts every host name: the TLS
/// connection is then encrypted to whoever answers, including an attacker in the middle
/// (CWE-295).
///
/// Reported are `checkServerTrusted` and `checkClientTrusted` methods whose body is empty or
/// only returns, and `verify(String, SSLSession)` methods whose body is only `return true;`,
/// in classes and anonymous classes. So are a lambda `(host, session) -> true` passed to
/// `setHostnameVerifier`, `setDefaultHostnameVerifier` or `hostnameVerifier`, and the
/// ready-made verifiers that accept every host, `NoopHostnameVerifier` and
/// `ALLOW_ALL_HOSTNAME_VERIFIER`.
pub(crate) struct TrustAllCertificates(RuleInfo);

impl TrustAllCertificates {
    pub(crate) fn new() -> Self {
        Self(info(
            "trust-all-certificates",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "a certificate or host name check accepts everything",
        ))
    }
}

impl Default for TrustAllCertificates {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrustAllCertificates {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(block) = body(method) else { continue };
            let message = if is_method(method, "checkServerTrusted", 2)
                || is_method(method, "checkServerTrusted", 3)
            {
                if !checks_nothing(block) {
                    continue;
                }
                "this `checkServerTrusted` accepts every certificate"
            } else if is_method(method, "checkClientTrusted", 2) || is_method(method, "checkClientTrusted", 3)
            {
                if !checks_nothing(block) {
                    continue;
                }
                "this `checkClientTrusted` accepts every certificate"
            } else if is_method(method, "verify", 2) && returns_only_true(block) {
                let session = crate::decl::parameters(method)
                    .get(1)
                    .and_then(|p| crate::scope::type_child(*p))
                    .and_then(crate::decl::simple_name)
                    == Some(b"SSLSession");
                if !session {
                    continue;
                }
                "this `verify` accepts every host name"
            } else {
                continue;
            };
            let Some(name) = method.child(NAME) else { continue };
            cx.report(name, message)
                .note("the connection is then open to anyone in the middle; leave the platform's checks in place")
                .emit();
        }
        let mut verifiers = Vec::new();
        for (_, call) in
            calls_named(cx, &["setHostnameVerifier", "setDefaultHostnameVerifier", "hostnameVerifier"])
        {
            verifiers.extend(
                call.arguments().map(unparen).filter(|a| a.kind() == LAMBDA_EXPR && lambda_returns_true(*a)),
            );
        }
        for expr in news_of(cx, &["NoopHostnameVerifier", "AllowAllHostnameVerifier"]) {
            let class = expr.child(CLASS_TYPE).and_then(SyntaxNode::last_token);
            if class.is_some_and(|c| {
                c.text() == b"NoopHostnameVerifier" || c.text() == b"AllowAllHostnameVerifier"
            }) {
                verifiers.push(expr);
            }
        }
        for access in cx.nodes_of(FIELD_ACCESS) {
            let name = access.last_token().map(tx0_syntax::SyntaxToken::text);
            let noop = name == Some(b"ALLOW_ALL_HOSTNAME_VERIFIER")
                || (name == Some(b"INSTANCE")
                    && access
                        .first_child()
                        .and_then(SyntaxNode::last_token)
                        .is_some_and(|t| t.text() == b"NoopHostnameVerifier"));
            if noop {
                verifiers.push(access);
            }
        }
        verifiers.sort_by_key(|n| n.text_range().start);
        verifiers.dedup();
        for node in verifiers {
            cx.report(node, "this hostname verifier accepts every host name")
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
    let value = unparen(body);
    params == 2
        && ((value.kind() == LITERAL && value.first_token().is_some_and(|t| t.kind() == TRUE_KW))
            || (body.kind() == BLOCK && returns_only_true(body)))
}

/// Whether a body is empty or does nothing but return.
fn checks_nothing(block: SyntaxNode<'_>) -> bool {
    block.children().all(|s| s.kind() == RETURN_STMT && s.first_child().is_none())
}

fn returns_only_true(block: SyntaxNode<'_>) -> bool {
    let mut statements = block.children();
    let (Some(ret), None) = (statements.next(), statements.next()) else { return false };
    ret.kind() == RETURN_STMT
        && ret
            .first_child()
            .map(unparen)
            .is_some_and(|v| v.kind() == LITERAL && v.first_token().is_some_and(|t| t.kind() == TRUE_KW))
}
