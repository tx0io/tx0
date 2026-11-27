use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is, string_value};
use crate::scope::Scopes;

/// `Cipher.getInstance("DES/CBC/PKCS5Padding")` asks for a cipher that is broken or too
/// small for today: DES and its triple form, RC2, RC4 and Blowfish. Their keys can be found
/// by search or their output told apart from random, so the data they protect is readable.
/// The same names given to `KeyGenerator` or `SecretKeyFactory` make keys for them.
/// Old protocols that require one of these ciphers are the deliberate exception.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "data is encrypted with DES, triple DES, RC2, RC4 or Blowfish",
        ))
    }
}

impl Default for WeakCipher {
    fn default() -> Self {
        Self::new()
    }
}

/// Broken ciphers, by the first part of a transformation, in upper case.
const WEAK: [&str; 8] = ["DES", "DESEDE", "TRIPLEDES", "3DES", "RC2", "RC4", "ARCFOUR", "BLOWFISH"];

impl Rule for WeakCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getInstance"]) {
            let class = ["Cipher", "KeyGenerator", "SecretKeyFactory"]
                .into_iter()
                .find(|c| receiver_is(&scopes, &call, c));
            let Some(class) = class else { continue };
            let Some(name) = call.arguments().next().and_then(string_value) else { continue };
            let algorithm = name.split('/').next().unwrap_or("").trim().to_ascii_uppercase();
            if WEAK.contains(&algorithm.as_str()) {
                found.push((node, class, name));
            }
        }
        for (node, class, name) in found {
            cx.report(node, format!("`{class}` is asked for the weak cipher `{name}`"))
                .note("AES with a mode such as GCM is the usual choice")
                .emit();
        }
    }
}
