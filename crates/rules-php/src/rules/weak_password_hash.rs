use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, one_line, string_value};

/// `md5($password)`: MD5 and SHA-1 are fast, so an attacker who gets the stored hashes can
/// try billions of passwords per second, and unsalted ones fall to lookup tables.
/// Passwords belong in `password_hash`. A hash is reported when what it hashes is named
/// like a password. Code that checks or upgrades old hashes uses these on purpose, so
/// the rule is not in the default set.
pub(crate) struct WeakPasswordHash(RuleInfo);

impl WeakPasswordHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-password-hash",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-916"],
            "a password is hashed with a fast general-purpose hash",
        ))
    }
}

fn names_password(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    (lower.contains("password")
        || lower.contains("passwd")
        || lower.contains("$pwd")
        || lower.contains("$pass"))
        && !lower.contains("password_hash")
        && !lower.contains("reset")
}

impl Rule for WeakPasswordHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for call in calls(cx) {
            let (arg, algorithm) = match call.name() {
                "md5" | "sha1" | "crc32" => (call.arg(0), call.name().to_owned()),
                "hash" => match call.arg(0).and_then(string_value) {
                    Some(a) if matches!(a.to_ascii_lowercase().as_str(), "md5" | "sha1" | "crc32b") => {
                        (call.arg(1), a)
                    }
                    _ => continue,
                },
                _ => continue,
            };
            let Some(arg) = arg else { continue };
            if names_password(&one_line(cx, arg)) {
                found.push((call.node, algorithm));
            }
        }
        for (node, algorithm) in found {
            cx.report(node, format!("a password is hashed with {algorithm}"))
                .note("fast hashes can be guessed at billions of tries per second; use `password_hash` and `password_verify`")
                .emit();
        }
    }
}
