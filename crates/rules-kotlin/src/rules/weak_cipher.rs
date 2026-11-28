use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Cipher.getInstance("DES")`, `"RC4"` or `"AES/ECB/PKCS5Padding"` encrypt weakly: DES and RC4
/// are broken, and ECB encrypts equal blocks to equal output, which shows patterns of the plain
/// text. `"AES"` alone means ECB on the JVM. AES in GCM mode is the usual choice.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a cipher is created with a broken algorithm or ECB mode",
        ))
    }
}

impl Default for WeakCipher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCipher {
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
            let Some(transformation) = string_value(unparen(arg)) else { continue };
            let upper = transformation.to_ascii_uppercase();
            let algorithm = upper.split('/').next().unwrap_or("");
            let reason = if matches!(
                algorithm,
                "DES" | "DESEDE" | "TRIPLEDES" | "RC4" | "ARCFOUR" | "RC2" | "BLOWFISH"
            ) {
                "a broken algorithm"
            } else if upper.contains("/ECB/") || upper == "AES" {
                "ECB mode, which shows patterns of the plain text"
            } else {
                continue;
            };
            cx.report(arg, format!("`{transformation}` uses {reason}")).note("use AES in GCM mode").emit();
        }
    }
}
