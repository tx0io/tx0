use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_METHOD, ASSIGN_EXPR, BLOCK, IDENT, LAMBDA_EXPR, MEMBER_ACCESS, RETURN_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{operation, unparen};

/// A validation callback that returns `true` whatever it is given accepts any certificate,
/// so anyone between the client and the server can read and change the traffic. The
/// callbacks checked are `ServerCertificateValidationCallback`,
/// `ServerCertificateCustomValidationCallback` and `RemoteCertificateValidationCallback`
/// assigned a lambda that returns the literal `true`, and
/// `DangerousAcceptAnyServerCertificateValidator`.
pub(crate) struct CertificateValidationDisabled(RuleInfo);

impl CertificateValidationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "certificate-validation-disabled",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-295"],
            "TLS certificate validation is switched off by a callback that accepts every certificate",
        ))
    }
}

impl Default for CertificateValidationDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CertificateValidationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CALLBACKS: [&[u8]; 3] = [
            b"ServerCertificateValidationCallback",
            b"ServerCertificateCustomValidationCallback",
            b"RemoteCertificateValidationCallback",
        ];
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = op.left.tokens().filter(|t| t.kind() == IDENT).last();
            if !target.is_some_and(|t| CALLBACKS.contains(&t.text())) || !accepts_all(op.right) {
                continue;
            }
            cx.report(assign, "this callback accepts every certificate").emit();
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access
                .child_tokens()
                .filter(|t| t.kind() == IDENT)
                .last()
                .is_some_and(|t| t.text() == b"DangerousAcceptAnyServerCertificateValidator")
            {
                cx.report(access, "this callback accepts every certificate").emit();
            }
        }
    }
}

/// Whether an expression is a lambda or anonymous method that returns `true` and nothing
/// else.
fn accepts_all(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != LAMBDA_EXPR && expr.kind() != ANONYMOUS_METHOD {
        return false;
    }
    let Some(body) = expr.children().last() else { return false };
    if body.kind() == BLOCK {
        let statements: Vec<_> = body.children().collect();
        return matches!(statements.as_slice(), [r] if r.kind() == RETURN_STMT && r.first_child().is_some_and(|v| v.text() == b"true"));
    }
    body.text() == b"true"
}
