use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `EVP_EncryptInit_ex(ctx, EVP_aes_256_cbc(), NULL, "0123456789abcdef...", iv)`: a key
/// written into the source is known to everyone who has the source or the binary, and a
/// fixed IV makes equal messages encrypt equally. Keys come from a key store or a key
/// derivation, IVs from a random source.
pub(crate) struct LiteralCryptographicKey(RuleInfo);

impl LiteralCryptographicKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-cryptographic-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-321"],
            "a cryptographic key or initialization vector is given as a string literal",
        ))
    }
}

impl Default for LiteralCryptographicKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralCryptographicKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: Vec<&[u8]> = KEYED.iter().map(|(n, _)| *n).collect();
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some((_, positions)) = KEYED.iter().find(|(n, _)| *n == call.name()) else { continue };
            for &(index, what) in *positions {
                let Some(arg) = args.get(index) else { continue };
                let literal = crate::syntax::unparen(*arg);
                let literal = if literal.kind() == tx0_c::kind::CAST_EXPR {
                    literal.children().last().unwrap_or(literal)
                } else {
                    literal
                };
                if literal_string(literal).is_none() {
                    continue;
                }
                let name = String::from_utf8_lossy(call.name()).into_owned();
                cx.report(*arg, format!("the {what} given to `{name}` is a string literal")).emit();
            }
        }
    }
}

/// Functions of OpenSSL with the positions of their key and IV arguments.
/// An argument position and what is passed there.
type Position = (usize, &'static str);

const KEYED: &[(&[u8], &[Position])] = &[
    (b"EVP_EncryptInit_ex", &[(3, "key"), (4, "IV")]),
    (b"EVP_DecryptInit_ex", &[(3, "key"), (4, "IV")]),
    (b"EVP_CipherInit_ex", &[(3, "key"), (4, "IV")]),
    (b"EVP_EncryptInit", &[(2, "key"), (3, "IV")]),
    (b"EVP_DecryptInit", &[(2, "key"), (3, "IV")]),
    (b"AES_set_encrypt_key", &[(0, "key")]),
    (b"AES_set_decrypt_key", &[(0, "key")]),
    (b"HMAC", &[(1, "key")]),
    (b"HMAC_Init_ex", &[(1, "key")]),
];
