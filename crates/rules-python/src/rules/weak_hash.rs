use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::{string_value, unparen};

/// `hashlib.md5(data)`, `hashlib.sha1(data)`: collisions for MD5 and SHA-1 can be made on
/// purpose, so neither protects signatures, certificates, tokens or passwords any more
/// (CWE-328). SHA-256 or newer, or a password hash such as `hashlib.scrypt`, fits those
/// uses.
///
/// Calls that say `usedforsecurity=False`, which Python 3.9 added for checksums and cache
/// keys, are left alone. `hashlib.new` is reported when its name is a literal naming one of
/// the weak algorithms.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-hash",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-328"],
            "MD5 or SHA-1 is used without `usedforsecurity=False`",
        ))
    }
}

impl Default for WeakHash {
    fn default() -> Self {
        Self::new()
    }
}

const WEAK: &[&str] = &["md4", "md5", "sha1", "sha", "md5-sha1"];

impl Rule for WeakHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = [
            "hashlib.md5",
            "hashlib.sha1",
            "hashlib.new",
            "Crypto.Hash.MD5.new",
            "Crypto.Hash.SHA1.new",
            "Cryptodome.Hash.MD5.new",
            "Cryptodome.Hash.SHA1.new",
            "cryptography.hazmat.primitives.hashes.MD5",
            "cryptography.hazmat.primitives.hashes.SHA1",
        ];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("usedforsecurity").and_then(keyword_constant) == Some(Keyword::False) {
                continue;
            }
            let algorithm = if name == "hashlib.new" {
                let Some(value) = args.get(0, "name").map(unparen).and_then(string_value) else { continue };
                let lower = String::from_utf8_lossy(&value.value).to_ascii_lowercase();
                if !WEAK.contains(&lower.as_str()) {
                    continue;
                }
                lower.to_ascii_uppercase()
            } else if name.to_ascii_lowercase().contains("md5") {
                "MD5".to_owned()
            } else {
                "SHA-1".to_owned()
            };
            cx.report(call, format!("{algorithm} is not safe against collisions made on purpose"))
                .note("use SHA-256 or newer, or pass `usedforsecurity=False` for a checksum")
                .emit();
        }
    }
}
