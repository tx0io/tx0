use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, calls_named};
use crate::types::type_of;

use super::info;

/// Encryption with PKCS#1 v1.5 padding can be broken by an attacker who learns whether
/// decryption of chosen ciphertexts succeeds, which servers often reveal. OAEP padding does
/// not have this weakness. The rule reports `RSAEncryptionPadding.Pkcs1` and the legacy
/// `Encrypt(data, false)` of `RSACryptoServiceProvider`.
pub(crate) struct RsaPkcs1Encryption(RuleInfo);

impl RsaPkcs1Encryption {
    pub(crate) fn new() -> Self {
        Self(info(
            "rsa-pkcs1-encryption",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-780"],
            "RSA encryption uses PKCS#1 v1.5 padding, which is open to padding oracle attacks",
        ))
    }
}

impl Default for RsaPkcs1Encryption {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RsaPkcs1Encryption {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Encrypt"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access.text() == b"RSAEncryptionPadding.Pkcs1" {
                cx.report(access, "RSA encryption with PKCS#1 v1.5 padding").note("use OAEP padding").emit();
            }
        }
        for call in calls_named(cx, &["Encrypt"]) {
            let args: Vec<_> = call.arguments().collect();
            let legacy = call.receiver.and_then(type_of).is_some_and(|t| t == "RSACryptoServiceProvider");
            if legacy && args.len() == 2 && bool_value(args[1]) == Some(false) {
                cx.report(call.node, "RSA encryption with PKCS#1 v1.5 padding")
                    .note("use OAEP padding")
                    .emit();
            }
        }
    }
}
