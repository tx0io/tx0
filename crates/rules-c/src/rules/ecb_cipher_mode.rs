use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `EVP_aes_128_ecb()`: in electronic codebook mode every block is encrypted on its own,
/// so patterns of the plaintext show in the ciphertext; an authenticated mode such as GCM
/// hides them and detects tampering.
///
/// Only files that include an OpenSSL header count.
pub(crate) struct EcbCipherMode(RuleInfo);

impl EcbCipherMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "ecb-cipher-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a block cipher is used in ECB mode, which encrypts equal blocks to equal ciphertext",
        ))
    }
}

impl Default for EcbCipherMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EcbCipherMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).any(|d| cx.text_of(d).contains("openssl/")) {
            return;
        }
        for call in
            Calls::prefixed(cx, &[b"EVP_aes_", b"EVP_aria_", b"EVP_camellia_", b"EVP_sm4_", b"AES_ecb_"])
        {
            let name = call.name();
            let ecb = name.ends_with(b"_ecb") || name == b"AES_ecb_encrypt";
            if !ecb || !library_function(&scopes, name) || crate::syntax::recovered(call.node) {
                continue;
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report(
                call.node,
                format!("`{shown}` encrypts in ECB mode, which shows patterns of the plaintext"),
            )
            .emit();
        }
    }
}
