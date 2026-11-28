use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::SELECTOR_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::unparen;

/// `CipherSuites: []uint16{tls.TLS_RSA_WITH_RC4_128_SHA}`: some TLS cipher suites use
/// broken ciphers such as RC4 or triple DES, or CBC with SHA-256 constructions that are
/// open to timing attacks, and the standard library lists them in
/// `tls.InsecureCipherSuites`. A connection that negotiates one can be read or altered.
/// Go's default choice of suites leaves them out.
///
/// Reported are uses of the constants of `crypto/tls` for the suites with RC4, with triple
/// DES, and with AES-CBC and SHA-256, resolved through the imports.
pub(crate) struct InsecureCipherSuite(RuleInfo);

impl InsecureCipherSuite {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-cipher-suite",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a TLS configuration names a cipher suite that is known to be insecure",
        ))
    }
}

impl Default for InsecureCipherSuite {
    fn default() -> Self {
        Self::new()
    }
}

const SUITES: [&[u8]; 8] = [
    b"TLS_RSA_WITH_RC4_128_SHA",
    b"TLS_RSA_WITH_3DES_EDE_CBC_SHA",
    b"TLS_RSA_WITH_AES_128_CBC_SHA256",
    b"TLS_ECDHE_ECDSA_WITH_RC4_128_SHA",
    b"TLS_ECDHE_RSA_WITH_RC4_128_SHA",
    b"TLS_ECDHE_RSA_WITH_3DES_EDE_CBC_SHA",
    b"TLS_ECDHE_ECDSA_WITH_AES_128_CBC_SHA256",
    b"TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA256",
];

impl Rule for InsecureCipherSuite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SELECTOR_EXPR]).imports(&["crypto/tls"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/tls") {
            return;
        }
        let scopes = Scopes::of(cx);
        for selector in cx.nodes_of(SELECTOR_EXPR) {
            let Some((b"crypto/tls", suite)) = scopes.imported(unparen(selector)) else { continue };
            if !SUITES.contains(&suite) {
                continue;
            }
            let suite = String::from_utf8_lossy(suite);
            cx.report(selector, format!("the cipher suite `{suite}` is insecure"))
                .note("leave `CipherSuites` unset to use Go's defaults, or pick suites with AES-GCM or ChaCha20")
                .emit();
        }
    }
}
