use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `rsa.EncryptPKCS1v15(rand.Reader, pub, msg)`: the PKCS #1 v1.5 padding for encryption
/// lets anyone who can tell whether a ciphertext decrypts with valid padding recover the
/// plaintext with enough queries, and timing or error messages usually tell. OAEP, with
/// `rsa.EncryptOAEP`, has no such weakness; signatures with PKCS #1 v1.5 are not affected.
///
/// Reported are calls of `EncryptPKCS1v15`, `DecryptPKCS1v15` and
/// `DecryptPKCS1v15SessionKey` of `crypto/rsa`, resolved through the imports. Protocols
/// that prescribe the padding still need it, so the rule is strict.
pub(crate) struct RsaPkcs1v15Encryption(RuleInfo);

impl RsaPkcs1v15Encryption {
    pub(crate) fn new() -> Self {
        Self(info(
            "rsa-pkcs1v15-encryption",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-780"],
            "data is encrypted with RSA and PKCS #1 v1.5 padding, which leaks the plaintext to padding queries",
        ))
    }
}

impl Default for RsaPkcs1v15Encryption {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RsaPkcs1v15Encryption {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["crypto/rsa"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/rsa") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"crypto/rsa", function)) = called(&scopes, call) else { continue };
            if !matches!(function, b"EncryptPKCS1v15" | b"DecryptPKCS1v15" | b"DecryptPKCS1v15SessionKey") {
                continue;
            }
            let function = String::from_utf8_lossy(function);
            cx.report(call, format!("`rsa.{function}` uses the PKCS #1 v1.5 padding for encryption"))
                .note("use `rsa.EncryptOAEP` and `rsa.DecryptOAEP`")
                .emit();
        }
    }
}
