use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::constant_password_salt::fixed;
use super::info;
use crate::syntax::{calls_named, in_test_code, text_has};

/// `AesGcm`, `AesCcm` and `ChaCha20Poly1305` need a nonce that is never used twice with one
/// key. Two messages encrypted under the same key and nonce give away the exclusive or of
/// their plaintexts, and with GCM also the key that authenticates every message, so that
/// anyone can forge them. A nonce written in the code repeats on every call.
///
/// Reported is the first argument of an `Encrypt` call with four or more arguments, the
/// shape of these ciphers' method, in a file that names one of them, when it is fixed: an array of
/// literal bytes, a zeroed `new byte[n]`, the bytes of a string literal, or a variable or
/// field initialized with literal bytes and used for nothing else. Tests, which check known
/// results, are left alone.
pub(crate) struct ConstantAeadNonce(RuleInfo);

impl ConstantAeadNonce {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-aead-nonce",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-323"],
            "an authenticated cipher encrypts with a nonce fixed in the code, which repeats for every message",
        ))
    }
}

impl Default for ConstantAeadNonce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantAeadNonce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["AesGcm", "AesCcm", "ChaCha20Poly1305"]) || in_test_code(cx, cx.tree().root()) {
            return;
        }
        let nonces: Vec<SyntaxNode<'_>> = calls_named(cx, &["Encrypt"])
            .filter(|c| c.arg_count() >= 4)
            .filter_map(|c| c.arguments().next())
            .collect();
        for &nonce in &nonces {
            if fixed(nonce, &nonces) {
                cx.report(nonce, "the nonce of this encryption is fixed in the code, so it repeats")
                    .note("use a fresh nonce for every message, from a counter or `RandomNumberGenerator`, and send it along")
                    .emit();
            }
        }
    }
}
