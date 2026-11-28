use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CALL_EXPR, NAME_REF};

use super::info;
use crate::syntax::{call_args, call_name, parts, string_value};

/// `MD5(...)`, `SHA1(...)`, `HASHBYTES('MD5', ...)`, `DBMS_CRYPTO.HASH_MD5`: these hashes
/// are broken for collisions and fast enough to guess passwords from. For passwords a slow
/// salted function is needed, for signatures and integrity a SHA-2 hash.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-hash",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-328"],
            "a value is hashed with MD5 or SHA-1",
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
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = call_name(call) else { continue };
            let qualified =
                call.first_child().filter(|c| c.kind() == NAME_REF).map(parts).unwrap_or_default();
            let weak = match name.as_str() {
                "md5" | "sha1" | "sha" => {
                    qualified.len() == 1 || qualified.iter().any(|p| p == "dbms_obfuscation_toolkit")
                }
                "hash_md5" | "hash_sh1" => true,
                "hashbytes" => call_args(call).first().and_then(|a| string_value(*a)).is_some_and(|alg| {
                    matches!(alg.to_ascii_uppercase().as_str(), "MD2" | "MD4" | "MD5" | "SHA" | "SHA1")
                }),
                "digest" => call_args(call)
                    .get(1)
                    .and_then(|a| string_value(*a))
                    .is_some_and(|alg| matches!(alg.to_ascii_lowercase().as_str(), "md5" | "sha1")),
                _ => false,
            };
            if weak {
                super::report(cx, call, "MD5 and SHA-1 are too weak for passwords and signatures").emit();
            }
        }
    }
}
