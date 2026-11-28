use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `cipher.NewCBCEncrypter(block, iv)`: CBC, CFB, OFB and CTR hide the content but do not
/// detect changes to it, so an attacker can flip bits of the plaintext, and with CBC often
/// decrypt it through padding errors. An authenticated mode such as GCM, or a MAC over
/// the ciphertext, makes changes detectable.
///
/// Reported are calls of `NewCBCEncrypter`, `NewCBCDecrypter`, `NewCFBEncrypter`,
/// `NewCFBDecrypter`, `NewOFB` and `NewCTR` of `crypto/cipher` in a file that does not
/// import `crypto/hmac`.
pub(crate) struct UnauthenticatedCipherMode(RuleInfo);

impl UnauthenticatedCipherMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "unauthenticated-cipher-mode",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-353"],
            "data is encrypted with a mode that does not detect changes to the ciphertext",
        ))
    }
}

impl Default for UnauthenticatedCipherMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnauthenticatedCipherMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"crypto/cipher") || scope::imports(tree, b"crypto/hmac") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"crypto/cipher", mode)) = called(&scopes, call) else { continue };
            let name = match mode {
                b"NewCBCEncrypter" | b"NewCBCDecrypter" => "CBC",
                b"NewCFBEncrypter" | b"NewCFBDecrypter" => "CFB",
                b"NewOFB" => "OFB",
                b"NewCTR" => "CTR",
                _ => continue,
            };
            cx.report(call, format!("{name} does not detect changes to the ciphertext"))
                .note("use an authenticated mode such as `cipher.NewGCM`, or add a MAC")
                .emit();
        }
    }
}
