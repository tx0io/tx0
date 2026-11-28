use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, string_value};

/// `openssl_encrypt($data, 'des-ede3-cbc', $key)` or `'aes-128-ecb'`: DES, triple DES,
/// RC2, RC4 and Blowfish are broken or too small, and ECB mode encrypts equal blocks to
/// equal output, which shows the structure of the data. Use an authenticated mode such as
/// AES-GCM.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Default,
            Level::Error,
            &["security", "cwe-327"],
            "data is encrypted with a broken cipher or in ECB mode",
        ))
    }
}

/// Why a cipher method is weak, if it is.
fn weakness(method: &str) -> Option<&'static str> {
    let lower = method.to_ascii_lowercase();
    if lower.starts_with("des") {
        return Some("DES and triple DES are broken or too small");
    }
    if lower.starts_with("rc2") || lower.starts_with("rc4") {
        return Some("RC2 and RC4 are broken");
    }
    if lower.starts_with("bf") || lower.starts_with("blowfish") {
        return Some("Blowfish has a block size too small for today");
    }
    if lower.ends_with("-ecb") || lower == "ecb" {
        return Some("ECB mode turns equal blocks into equal output");
    }
    None
}

impl Rule for WeakCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = calls(cx)
            .filter(|c| matches!(c.name(), "openssl_encrypt" | "openssl_decrypt"))
            .filter_map(|c| {
                let arg = c.arg(1)?;
                let method = string_value(arg)?;
                Some((arg, method.clone(), weakness(&method)?))
            })
            .collect();
        for (node, method, why) in found {
            cx.report(node, format!("the cipher `{method}` is weak"))
                .note(format!("{why}; use an authenticated mode such as aes-256-gcm"))
                .emit();
        }
    }
}
