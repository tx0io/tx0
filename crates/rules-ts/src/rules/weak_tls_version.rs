use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::PROPERTY;

use super::{calls, info};

/// SSL 3.0, TLS 1.0 and TLS 1.1 have known attacks and are no longer accepted by current
/// browsers and standards. A server or client that allows them lets an attacker push the
/// connection down to one of them.
///
/// Reported are Node's TLS options `minVersion` with `"TLSv1"` or `"TLSv1.1"`, and
/// `secureProtocol` with a method that selects SSL 3.0, TLS 1.0 or TLS 1.1.
pub(crate) struct WeakTlsVersion(RuleInfo);

impl WeakTlsVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-tls-version",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "a TLS connection allows SSL 3.0, TLS 1.0 or TLS 1.1",
        ))
    }
}

impl Default for WeakTlsVersion {
    fn default() -> Self {
        Self::new()
    }
}

const OLD_METHODS: [&str; 9] = [
    "SSLv2_method",
    "SSLv3_method",
    "TLSv1_method",
    "TLSv1_1_method",
    "SSLv3_client_method",
    "SSLv3_server_method",
    "TLSv1_client_method",
    "TLSv1_server_method",
    "TLSv1_1_client_method",
];

impl Rule for WeakTlsVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for property in cx.nodes_of(PROPERTY) {
            let Some(name) = calls::property_name(property) else { continue };
            let Some(value) = property.children().last().and_then(calls::string) else { continue };
            let weak = match name.as_slice() {
                b"minVersion" => value == "TLSv1" || value == "TLSv1.1",
                b"secureProtocol" => OLD_METHODS.contains(&value.as_str()),
                _ => false,
            };
            if weak {
                cx.report(
                    property,
                    format!("`{value}` allows a protocol version with known attacks; use TLS 1.2 or later"),
                )
                .emit();
            }
        }
    }
}
