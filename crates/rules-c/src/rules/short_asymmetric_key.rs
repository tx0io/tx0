use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `RSA_generate_key_ex(rsa, 1024, e, NULL)`: keys and groups of fewer than 2048 bits
/// can be broken with the resources of a large organization, and current guidance asks
/// for at least 2048.
pub(crate) struct ShortAsymmetricKey(RuleInfo);

impl ShortAsymmetricKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "short-asymmetric-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA, DSA or Diffie-Hellman key or group is generated with fewer than 2048 bits",
        ))
    }
}

impl Default for ShortAsymmetricKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShortAsymmetricKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(
            cx,
            &[
                b"RSA_generate_key",
                b"RSA_generate_key_ex",
                b"DSA_generate_parameters_ex",
                b"DH_generate_parameters_ex",
                b"EVP_PKEY_CTX_set_rsa_keygen_bits",
                b"EVP_PKEY_CTX_set_dsa_paramgen_bits",
                b"EVP_PKEY_CTX_set_dh_paramgen_prime_len",
            ],
        ) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = usize::from(call.name() != b"RSA_generate_key");
            let Some(bits) = args.get(index) else { continue };
            let Some(value) = constant(*bits) else { continue };
            if value >= 2048 || value <= 0 {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(*bits, format!("`{name}` is given {value} bits, fewer than 2048")).emit();
        }
    }
}
