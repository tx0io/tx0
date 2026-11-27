use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is, string_value};
use crate::scope::Scopes;

/// `Cipher.getInstance("AES/ECB/PKCS5Padding")` encrypts every block on its own, so equal
/// blocks of plain text give equal blocks of cipher text and patterns in the data show
/// through. A block cipher named without a mode, as `Cipher.getInstance("AES")`, gets ECB
/// by default. RSA without padding, `"RSA/ECB/NoPadding"`, is deterministic and malleable.
///
/// For RSA, `ECB` in the name means nothing, and `"RSA/ECB/OAEPWithSHA-256AndMGF1Padding"`
/// is fine. ECB is also how a single block is encrypted on purpose, as for the header
/// protection of QUIC, so the rule is not in the default tier.
pub(crate) struct InsecureCipherMode(RuleInfo);

impl InsecureCipherMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-cipher-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a cipher is requested in ECB mode, or RSA without padding",
        ))
    }
}

impl Default for InsecureCipherMode {
    fn default() -> Self {
        Self::new()
    }
}

/// Block ciphers whose default mode is ECB, in upper case.
const BLOCK: [&str; 8] = ["AES", "DES", "DESEDE", "BLOWFISH", "RC2", "CAMELLIA", "SEED", "ARIA"];

impl Rule for InsecureCipherMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getInstance"]) {
            if !receiver_is(&scopes, &call, "Cipher") {
                continue;
            }
            let Some(name) = call.arguments().next().and_then(string_value) else { continue };
            let upper = name.to_ascii_uppercase();
            let parts: Vec<&str> = upper.split('/').map(str::trim).collect();
            let message = match parts.as_slice() {
                [algorithm, ..] if algorithm.starts_with("RSA") => {
                    if parts.get(2) == Some(&"NOPADDING") {
                        format!("`{name}` is RSA without padding")
                    } else {
                        continue;
                    }
                }
                [algorithm] if BLOCK.contains(algorithm) => {
                    format!("`{name}` names no mode, and the default is ECB")
                }
                [_, "ECB", ..] => format!("`{name}` uses ECB mode"),
                _ => continue,
            };
            found.push((node, message));
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("an authenticated mode such as GCM hides patterns; RSA needs OAEP padding")
                .emit();
        }
    }
}
