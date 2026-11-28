use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `MD5_Init`, `SHA1`, `EVP_des_cbc` or `RC4_set_key`: MD4, MD5 and SHA-1 have practical
/// collision attacks, and DES, RC2, RC4 and Blowfish keys or streams can be broken. They
/// are fine for checksums that no attacker controls, not for signatures, passwords or
/// encryption; SHA-256 and AES are the usual replacements.
///
/// Only names of OpenSSL's interface count, in files that include an OpenSSL header and
/// do not declare or define the names themselves.
pub(crate) struct WeakCryptography(RuleInfo);

impl WeakCryptography {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cryptography",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a hash or cipher that is broken for security purposes is used",
        ))
    }
}

impl Default for WeakCryptography {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCryptography {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let openssl =
            cx.nodes_of(tx0_cpp::kind::INCLUDE_DIRECTIVE).any(|d| cx.text_of(d).contains("openssl/"));
        if !openssl {
            return;
        }
        let prefixes: [&[u8]; 15] = [
            b"MD4",
            b"MD5",
            b"SHA1",
            b"DES_",
            b"RC2_",
            b"RC4",
            b"BF_",
            b"EVP_md4",
            b"EVP_md5",
            b"EVP_sha1",
            b"EVP_des_",
            b"EVP_rc4",
            b"EVP_rc2_",
            b"EVP_bf_",
            b"EVP_rc2",
        ];
        for call in Calls::prefixed(cx, &prefixes) {
            let name = call.name();
            let exact =
                [&b"MD4"[..], b"MD5", b"SHA1", b"RC4", b"EVP_md4", b"EVP_md5", b"EVP_sha1", b"EVP_rc4"];
            let family = exact.contains(&name)
                || [
                    &b"MD4_"[..],
                    b"MD5_",
                    b"SHA1_",
                    b"DES_",
                    b"RC2_",
                    b"RC4_",
                    b"BF_",
                    b"EVP_des_",
                    b"EVP_rc4_",
                    b"EVP_rc2_",
                    b"EVP_bf_",
                ]
                .iter()
                .any(|p| name.starts_with(p));
            if !family || scopes.mentions(name) || !as_written(&scopes, call.node) {
                continue;
            }
            let text = String::from_utf8_lossy(name).into_owned();
            cx.report(
                call.callee,
                format!("`{text}` uses an algorithm that is broken for security purposes"),
            )
            .note("use SHA-256 or stronger for hashes and AES for encryption")
            .emit();
        }
    }
}
