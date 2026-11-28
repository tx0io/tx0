use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, constant_bytes, method_call};

/// `cipher.NewCBCEncrypter(block, []byte("0123456789abcdef"))`: the initialization vector
/// or nonce of a cipher mode must differ for every message encrypted with the same key.
/// With a fixed one, equal messages encrypt to equal ciphertexts, and in CTR, OFB and GCM
/// two messages under the same nonce reveal their XOR, or let a forger sign anything.
/// IVs come from `crypto/rand` and travel with the ciphertext.
///
/// Reported are IVs and nonces that are constant bytes, as described for constant byte
/// values of the pack: given to `NewCBCEncrypter`, `NewCFBEncrypter`, `NewCTR` or
/// `NewOFB` of `crypto/cipher`, resolved through the imports, or as the nonce of a method
/// `Seal` in a file that imports `crypto/cipher`.
pub(crate) struct ConstantIv(RuleInfo);

impl ConstantIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-iv",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "data is encrypted with an initialization vector or nonce that is the same every time",
        ))
    }
}

impl Default for ConstantIv {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["crypto/cipher"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/cipher") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let iv = match called(&scopes, call) {
                Some((b"crypto/cipher", b"NewCBCEncrypter" | b"NewCFBEncrypter" | b"NewCTR" | b"NewOFB")) => {
                    args.get(1).copied()
                }
                _ if matches!(method_call(call), Some((_, b"Seal"))) && args.len() == 4 => {
                    args.get(1).copied()
                }
                _ => continue,
            };
            let Some(iv) = iv.filter(|iv| constant_bytes(&scopes, *iv)) else { continue };
            cx.report(iv, "the IV or nonce is the same for every message")
                .note("fill it from `crypto/rand` for each message and send it along with the ciphertext")
                .emit();
        }
    }
}
