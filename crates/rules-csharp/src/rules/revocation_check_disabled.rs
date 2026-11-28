use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, operation};

use super::info;

/// A revoked certificate was withdrawn by its issuer, often because its key was stolen.
/// `X509RevocationMode.NoCheck` and `CheckCertificateRevocationList = false` accept such
/// certificates as valid.
pub(crate) struct RevocationCheckDisabled(RuleInfo);

impl RevocationCheckDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "revocation-check-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-299"],
            "the revocation check of certificates is switched off",
        ))
    }
}

impl Default for RevocationCheckDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RevocationCheckDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Revocation"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access.text().ends_with(b"X509RevocationMode.NoCheck") {
                cx.report(access, "certificates are not checked for revocation").emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.left.text().ends_with(b"CheckCertificateRevocationList")
                && bool_value(op.right) == Some(false)
            {
                cx.report(assign, "certificates are not checked for revocation").emit();
            }
        }
    }
}
