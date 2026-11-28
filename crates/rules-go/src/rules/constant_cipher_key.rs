use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, constant_bytes};

/// `aes.NewCipher([]byte("0123456789abcdef"))`: a key written in the program is known to
/// everyone who has the binary or the source, so whatever it encrypts or authenticates is
/// open to them. Keys come from a secret store, the environment or a key derivation.
///
/// Reported is a key whose content the program fixes, as described for constant bytes in
/// the pack, given to `aes.NewCipher`, `des.NewCipher`, `des.NewTripleDESCipher`,
/// `rc4.NewCipher` or as the key of `hmac.New`.
pub(crate) struct ConstantCipherKey(RuleInfo);

impl ConstantCipherKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-cipher-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-321"],
            "a cipher or MAC is keyed with bytes written in the program",
        ))
    }
}

impl Default for ConstantCipherKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantCipherKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let crypto = [&b"crypto/aes"[..], b"crypto/des", b"crypto/hmac", b"crypto/rc4"];
        if !crypto.iter().any(|p| scope::imports(tree, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let at = match called(&scopes, call) {
                Some(
                    (b"crypto/aes" | b"crypto/rc4", b"NewCipher")
                    | (b"crypto/des", b"NewCipher" | b"NewTripleDESCipher"),
                ) => 0,
                Some((b"crypto/hmac", b"New")) => 1,
                _ => continue,
            };
            let Some(&key) = arguments(call).get(at) else { continue };
            if constant_bytes(&scopes, key) {
                cx.report(key, "the key is written in the program")
                    .note("load keys from a secret store or the environment")
                    .emit();
            }
        }
    }
}
