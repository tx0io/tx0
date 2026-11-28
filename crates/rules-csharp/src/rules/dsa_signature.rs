use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};

use crate::syntax::calls_named;
use crate::types::{type_child, type_text};

use super::info;

/// FIPS 186-5 no longer approves DSA for new signatures, and the .NET implementations limit
/// its key size. ECDSA or RSA with PSS padding are the usual replacements.
pub(crate) struct DsaSignature(RuleInfo);

impl DsaSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "dsa-signature",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "DSA is used for signatures, an algorithm that current standards no longer approve",
        ))
    }
}

impl Default for DsaSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DsaSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["DSA"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if type_child(new).map(type_text).is_some_and(|t| {
                t.ends_with("DSACryptoServiceProvider") || t.ends_with("DSACng") || t.ends_with("DSAOpenSsl")
            }) {
                cx.report(new, "DSA is no longer approved for signatures").emit();
            }
        }
        for call in calls_named(cx, &["Create"]) {
            if call.receiver_is(&["DSA", "System.Security.Cryptography.DSA"]) {
                cx.report(call.node, "DSA is no longer approved for signatures").emit();
            }
        }
    }
}
