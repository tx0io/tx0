use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EQ, EXPR_LIST, KEYED_ELEMENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::unparen;

/// `tls.Config{InsecureSkipVerify: true}`: the client accepts any certificate for any name,
/// so anyone on the path can impersonate the server and read or change the traffic, and
/// the encryption protects nothing. A test server's certificate can be trusted by adding
/// it to `RootCAs`, and a custom check belongs in `VerifyPeerCertificate` or
/// `VerifyConnection`.
///
/// Reported are `InsecureSkipVerify: true` in a composite literal and an assignment of
/// `true` to a field `InsecureSkipVerify`, with `true` the predeclared constant. A value
/// that comes from a flag or a setting is left alone: it is the user's choice.
pub(crate) struct TlsVerificationDisabled(RuleInfo);

impl TlsVerificationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "tls-verification-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "a TLS configuration turns off the verification of the server's certificate",
        ))
    }
}

impl Default for TlsVerificationDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TlsVerificationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[KEYED_ELEMENT, ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let is_true = |e: SyntaxNode<'_>| {
            let e = unparen(e);
            e.kind() == NAME && e.text() == b"true" && scopes.resolve(e) == Target::Builtin("true")
        };
        let mut found = Vec::new();
        for element in cx.nodes_of(KEYED_ELEMENT) {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            if key.kind() == NAME && key.text() == b"InsecureSkipVerify" && is_true(value) {
                found.push(element);
            }
        }
        for assign in cx.nodes_of(ASSIGN_STMT) {
            if assign.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            for (target, value) in targets.children().zip(values.children()) {
                let field = target.kind() == SELECTOR_EXPR
                    && target
                        .child_token(tx0_go::kind::IDENT)
                        .is_some_and(|t| t.text() == b"InsecureSkipVerify");
                if field && is_true(value) {
                    found.push(assign);
                }
            }
        }
        for node in found {
            cx.report(node, "certificate verification is turned off, so any server is trusted")
                .note("trust a specific certificate through `RootCAs` instead")
                .emit();
        }
    }
}
