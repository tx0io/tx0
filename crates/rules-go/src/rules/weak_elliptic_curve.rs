use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `ecdsa.GenerateKey(elliptic.P224(), rand.Reader)`: P-224 gives about 112 bits of
/// security, below the 128 bits that current guidance asks for keys that must last, and
/// `crypto/ecdh` and many peers no longer offer it. P-256 or Ed25519 is the usual choice.
///
/// Reported is a call of `elliptic.P224`, resolved through the imports.
pub(crate) struct WeakEllipticCurve(RuleInfo);

impl WeakEllipticCurve {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-elliptic-curve",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "a key uses the elliptic curve P-224, which is weaker than current guidance asks",
        ))
    }
}

impl Default for WeakEllipticCurve {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakEllipticCurve {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/elliptic") || !cx.text().contains("P224") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) == Some((b"crypto/elliptic", b"P224")) {
                cx.report(call, "P-224 offers about 112 bits of security")
                    .note("use P-256 or a stronger curve, or Ed25519")
                    .emit();
            }
        }
    }
}
