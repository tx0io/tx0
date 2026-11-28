use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, NAME};

/// Cryptographic algorithms need years of public review to be trusted. A class that
/// extends `MessageDigest` or one of the provider SPI classes is a home-made algorithm, or
/// a wrapper that can weaken a reviewed one.
///
/// Reported is a class that extends `MessageDigest`, `MessageDigestSpi`, `CipherSpi`,
/// `SignatureSpi`, `MacSpi` or `KeyGeneratorSpi`.
pub(crate) struct CustomCryptoAlgorithm(RuleInfo);

impl CustomCryptoAlgorithm {
    pub(crate) fn new() -> Self {
        Self(info(
            "homemade-crypto-class",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a class implements its own digest, cipher or signature by extending a JCA service class",
        ))
    }
}

impl Default for CustomCryptoAlgorithm {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CustomCryptoAlgorithm {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let base = class
                .child(EXTENDS_CLAUSE)
                .and_then(|c| c.children().next())
                .and_then(crate::decl::simple_name);
            if matches!(
                base,
                Some(
                    b"MessageDigest"
                        | b"MessageDigestSpi"
                        | b"CipherSpi"
                        | b"SignatureSpi"
                        | b"MacSpi"
                        | b"KeyGeneratorSpi"
                )
            ) {
                found.push(class);
            }
        }
        for class in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                "this class implements its own cryptographic algorithm",
            )
            .emit();
        }
    }
}
