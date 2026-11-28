use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::FIELD_ACCESS;

use super::support::calls_named;

/// The `none` algorithm of JSON Web Tokens means the token carries no signature, so
/// anyone can write one with any claims (CWE-347). `Algorithm.none()` of the auth0 library
/// and `SignatureAlgorithm.NONE` of jjwt choose it.
///
/// Reported is `Algorithm.none()` and `SignatureAlgorithm.NONE`.
pub(crate) struct UnsignedJwt(RuleInfo);

impl UnsignedJwt {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsigned-jwt",
            Tier::Default,
            Level::Error,
            &["security", "cwe-347"],
            "a JSON Web Token is created or checked with the none algorithm, which has no signature",
        ))
    }
}

impl Default for UnsignedJwt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsignedJwt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, FIELD_ACCESS])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["none"]) {
            if call.arg_count() == 0 && call.receiver.is_some_and(|r| r.text() == b"Algorithm") {
                found.push((node, "tokens with the `none` algorithm carry no signature"));
            }
        }
        for access in cx.nodes_of(FIELD_ACCESS) {
            if access.text() == b"SignatureAlgorithm.NONE" {
                found.push((access, "tokens with the `none` algorithm carry no signature"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
