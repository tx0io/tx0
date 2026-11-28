use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// RSA with PKCS #1 v1.5 padding is open to padding-oracle attacks, and without padding it is
/// not secure at all. `"RSA"` alone means `RSA/ECB/PKCS1Padding` on the JVM. OAEP padding,
/// as in `"RSA/ECB/OAEPWithSHA-256AndMGF1Padding"`, is the current choice.
pub(crate) struct RsaWithoutOaep(RuleInfo);

impl RsaWithoutOaep {
    pub(crate) fn new() -> Self {
        Self(info(
            "rsa-without-oaep",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-780"],
            "RSA encryption is set up without OAEP padding",
        ))
    }
}

impl Default for RsaWithoutOaep {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RsaWithoutOaep {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("getInstance") || !call.receiver().is_some_and(|r| names(r, "Cipher")) {
                continue;
            }
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(transformation) = string_value(arg) else { continue };
            let upper = transformation.to_ascii_uppercase();
            if !upper.starts_with("RSA") || upper.contains("OAEP") {
                continue;
            }
            cx.report(arg, format!("`{transformation}` encrypts with RSA without OAEP padding"))
                .note("use `RSA/ECB/OAEPWithSHA-256AndMGF1Padding`")
                .emit();
        }
    }
}
