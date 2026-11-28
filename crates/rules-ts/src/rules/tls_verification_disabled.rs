use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, PROPERTY};

use super::{calls, info};
use crate::syntax::{Constant, constant, operation};

/// A TLS client that does not verify the server's certificate talks to whoever answers,
/// including an attacker in the middle, while the connection still looks encrypted.
///
/// Reported are the option `rejectUnauthorized: false`, which Node's `tls` and `https`
/// modules and the libraries built on them accept, and an assignment of `"0"` or `0` to
/// `process.env.NODE_TLS_REJECT_UNAUTHORIZED`, which turns verification off for the whole
/// process.
pub(crate) struct TlsVerificationDisabled(RuleInfo);

impl TlsVerificationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "tls-verification-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "certificate verification of a TLS connection is turned off",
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
        Triggers::nodes(&[PROPERTY, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for property in cx.nodes_of(PROPERTY) {
            if calls::property_name(property).as_deref() != Some(b"rejectUnauthorized") {
                continue;
            }
            let Some(value) = property.children().last() else { continue };
            if constant(value) == Some(Constant::Bool(false)) {
                cx.report(property, "`rejectUnauthorized: false` accepts any certificate").emit();
            }
        }
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|op| op.operator == "=") else { continue };
            let target = calls::path(op.left);
            if !target
                .is_some_and(|p| calls::ends_with(&p, &["process", "env", "NODE_TLS_REJECT_UNAUTHORIZED"]))
            {
                continue;
            }
            let off = match constant(op.right) {
                Some(Constant::String(s)) => s == "0",
                Some(Constant::Number(n)) => n == 0.0,
                _ => false,
            };
            if off {
                cx.report(assignment, "this turns off certificate verification for every TLS connection")
                    .emit();
            }
        }
    }
}
