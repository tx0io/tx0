use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `HostnameVerifier { _, _ -> true }` or `override fun verify(...) = true` accepts a valid
/// certificate issued for any other host, which lets an attacker with any certificate
/// impersonate the server.
pub(crate) struct PermissiveHostnameVerifier(RuleInfo);

impl PermissiveHostnameVerifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "accept-any-hostname",
            Tier::Default,
            Level::Error,
            &["security", "cwe-297"],
            "a hostname verifier accepts every host, so a certificate for any name passes",
        ))
    }
}

impl Default for PermissiveHostnameVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PermissiveHostnameVerifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LAMBDA_EXPR) {
            let Some(call) = call_of_lambda(node) else { continue };
            if !matches!(call.name(), Some("HostnameVerifier" | "hostnameVerifier")) {
                continue;
            }
            let statements = statements(node);
            let [only] = statements.as_slice() else { continue };
            if !is_literal(*only, &[TRUE_KW]) {
                continue;
            }
            cx.report(node, "the hostname verifier accepts every host").emit();
        }
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("verify") || !has_modifier(decl, OVERRIDE_KW) || params(decl).len() != 2
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let always = match body.kind() {
                BLOCK => match statements(body).as_slice() {
                    [only] => {
                        only.kind() == RETURN_EXPR
                            && only.first_child().is_some_and(|v| is_literal(v, &[TRUE_KW]))
                    }
                    _ => false,
                },
                _ => is_literal(body, &[TRUE_KW]),
            };
            if !always || !enclosing_class(decl).is_some_and(|c| text(c).contains("HostnameVerifier")) {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, "the hostname verifier accepts every host").emit();
        }
    }
}
