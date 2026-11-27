use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `MessageDigest.getInstance("MD5")` and `"SHA-1"` are broken: collisions can be made on
/// purpose, so they cannot protect integrity or passwords. SHA-256 or better, and for passwords
/// a slow function such as PBKDF2, bcrypt or Argon2, hold up. Checksums for non-security
/// purposes may be fine, which is why the rule is not in the default tier.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "broken-digest-algorithm",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-328"],
            "a hash is computed with MD5 or SHA-1, which are broken for security uses",
        ))
    }
}

impl Default for WeakHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("getInstance")
                || !call.receiver().is_some_and(|r| names(r, "MessageDigest") || names(r, "Mac"))
            {
                continue;
            }
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(algorithm) = string_value(unparen(arg)) else { continue };
            let upper = algorithm.to_ascii_uppercase().replace('-', "");
            if !matches!(upper.as_str(), "MD5" | "MD4" | "MD2" | "SHA1" | "SHA" | "HMACMD5" | "HMACSHA1") {
                continue;
            }
            cx.report(arg, format!("`{algorithm}` is a broken hash algorithm"))
                .note("use SHA-256 or stronger")
                .emit();
        }
    }
}
