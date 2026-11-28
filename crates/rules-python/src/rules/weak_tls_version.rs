use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ATTRIBUTE_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::qualified;
use crate::scope::Scopes;

/// `ssl.PROTOCOL_TLSv1`, `ssl.TLSVersion.TLSv1_1`: SSL 2 and 3 and TLS 1.0 and 1.1 have
/// known attacks and are turned off by current clients and servers (CWE-326). Code that
/// still names them either allows them or pins a connection to them.
///
/// Reported are mentions of the protocol constants of `ssl` and `OpenSSL.SSL` for those
/// versions.
pub(crate) struct WeakTlsVersion(RuleInfo);

impl WeakTlsVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-tls-version",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "an SSL or early TLS version with known attacks is used",
        ))
    }
}

impl Default for WeakTlsVersion {
    fn default() -> Self {
        Self::new()
    }
}

const WEAK: &[&str] = &[
    "ssl.PROTOCOL_SSLv2",
    "ssl.PROTOCOL_SSLv3",
    "ssl.PROTOCOL_TLSv1",
    "ssl.PROTOCOL_TLSv1_1",
    "ssl.TLSVersion.SSLv3",
    "ssl.TLSVersion.TLSv1",
    "ssl.TLSVersion.TLSv1_1",
    "OpenSSL.SSL.SSLv2_METHOD",
    "OpenSSL.SSL.SSLv3_METHOD",
    "OpenSSL.SSL.TLSv1_METHOD",
    "OpenSSL.SSL.TLSv1_1_METHOD",
];

impl Rule for WeakTlsVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ATTRIBUTE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let Some(last) = crate::api::last_name(attr) else { continue };
            if !(last.starts_with(b"PROTOCOL_") || last.starts_with(b"SSLv") || last.starts_with(b"TLSv")) {
                continue;
            }
            if !crate::api::guess(cx, attr).is_some_and(|g| WEAK.contains(&g.as_str())) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = qualified(scopes, attr).filter(|q| WEAK.contains(&q.as_str())) else { continue };
            cx.report(attr, format!("`{name}` selects a protocol version with known attacks"))
                .note("use TLS 1.2 or newer, as `ssl.create_default_context()` does")
                .emit();
        }
    }
}
