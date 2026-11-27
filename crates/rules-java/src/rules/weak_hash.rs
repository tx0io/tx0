use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is, string_value};
use crate::scope::Scopes;

/// `MessageDigest.getInstance("MD5")` and `"SHA-1"` pick hash functions for which
/// collisions can be computed, so they no longer protect signatures, certificates or stored
/// passwords. The same holds for the shortcuts of Apache Commons Codec (`DigestUtils.md5Hex`,
/// `sha1Hex`) and Guava (`Hashing.md5()`, `Hashing.sha1()`).
///
/// Such hashes are still used for checksums and cache keys, where nobody attacks them, so
/// the rule is not in the default tier.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-hash",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-328"],
            "a hash function with known collisions, as MD5 or SHA-1, is requested",
        ))
    }
}

impl Default for WeakHash {
    fn default() -> Self {
        Self::new()
    }
}

/// Algorithm names of broken hash functions, in upper case.
const WEAK: [&str; 6] = ["MD2", "MD4", "MD5", "SHA", "SHA1", "SHA-1"];

const SHORTCUTS: [&str; 10] =
    ["md5", "md5Hex", "sha1", "sha1Hex", "shaHex", "sha", "getMd5Digest", "getSha1Digest", "md2", "md2Hex"];

impl Rule for WeakHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getInstance"]) {
            if !receiver_is(&scopes, &call, "MessageDigest") {
                continue;
            }
            let Some(name) = call.arguments().next().and_then(string_value) else { continue };
            if WEAK.contains(&name.to_ascii_uppercase().as_str()) {
                found.push((node, name));
            }
        }
        for (node, call) in calls_named(cx, &SHORTCUTS) {
            let commons = receiver_is(&scopes, &call, "DigestUtils");
            let guava = receiver_is(&scopes, &call, "Hashing") && call.arg_count() == 0;
            if commons || guava {
                found.push((node, String::from_utf8_lossy(call.name.text()).into_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, name) in found {
            cx.report(node, format!("`{name}` is a hash function with known collisions"))
                .note("SHA-256 or stronger resists collisions; passwords need a slow hash such as PBKDF2, bcrypt or Argon2")
                .emit();
        }
    }
}
