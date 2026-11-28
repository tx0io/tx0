use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `des.NewCipher(key)` or `rc4.NewCipher(key)`: DES has a key small enough to search
/// exhaustively, triple DES has a 64-bit block that leaks plaintext after a few gigabytes
/// under one key, and RC4 has biases that recover plaintext. AES in GCM mode, from
/// `crypto/aes` and `crypto/cipher`, or ChaCha20-Poly1305 are the usual choices.
///
/// Calls of `NewCipher` and `NewTripleDESCipher` of `crypto/des` and of `NewCipher` of
/// `crypto/rc4` are reported, resolved through the imports.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "data is encrypted with DES, triple DES or RC4, which are broken or too weak",
        ))
    }
}

impl Default for WeakCipher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["crypto/des", "crypto/rc4"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"crypto/des") && !scope::imports(tree, b"crypto/rc4") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let cipher = match called(&scopes, call) {
                Some((b"crypto/des", b"NewCipher")) => "DES",
                Some((b"crypto/des", b"NewTripleDESCipher")) => "triple DES",
                Some((b"crypto/rc4", b"NewCipher")) => "RC4",
                _ => continue,
            };
            cx.report(call, format!("{cipher} is too weak to protect data"))
                .note("use AES-GCM or ChaCha20-Poly1305")
                .emit();
        }
    }
}
