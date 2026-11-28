use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{LITERAL, TRUE_KW};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::syntax::unparen;

/// `ActiveMQ` turns `ObjectMessage` bodies back into objects with Java serialization, and
/// by default only for classes of trusted packages. `setTrustAllPackages(true)` lifts that
/// limit, so a message from anyone who can reach the broker can run the gadget chains of
/// any library on the class path (CWE-502), as `ActiveMQ`'s notes on `ObjectMessage` warn.
///
/// Reported is `setTrustAllPackages(true)`.
pub(crate) struct TrustAllPackages(RuleInfo);

impl TrustAllPackages {
    pub(crate) fn new() -> Self {
        Self(info(
            "trust-all-packages",
            Tier::Default,
            Level::Error,
            &["security", "cwe-502"],
            "an ActiveMQ connection factory is allowed to deserialize objects of every class",
        ))
    }
}

impl Default for TrustAllPackages {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrustAllPackages {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setTrustAllPackages"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setTrustAllPackages"]) {
            if call.receiver.is_some() && call.arguments().last().is_some_and(is_true) {
                found.push((
                    node,
                    "every class may now be deserialized from messages; list the trusted packages instead",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether an expression is the literal `true` or `Boolean.TRUE`.
fn is_true(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    (expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == TRUE_KW))
        || expr.text().ends_with(b"Boolean.TRUE")
}
