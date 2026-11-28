use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARG_LIST, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::types::{type_child, type_text};

use super::info;

/// The constructors of `Rfc2898DeriveBytes` that take no `HashAlgorithmName` use HMAC-SHA1,
/// which makes guessing passwords on GPUs cheaper than with SHA-256 or SHA-512. Passing the
/// algorithm, or calling `Rfc2898DeriveBytes.Pbkdf2`, makes the choice explicit.
pub(crate) struct KeyDerivationDefaultHash(RuleInfo);

impl KeyDerivationDefaultHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "key-derivation-default-hash",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "`Rfc2898DeriveBytes` is created without a hash algorithm, so it uses SHA-1",
        ))
    }
}

impl Default for KeyDerivationDefaultHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeyDerivationDefaultHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Rfc2898"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new).map(type_text).is_some_and(|t| t.ends_with("Rfc2898DeriveBytes")) {
                continue;
            }
            let Some(args) = new.child(ARG_LIST) else { continue };
            let count = args.children().filter(|a| a.kind() == ARG).count();
            if count < 4 && !args.text().windows(13).any(|w| w == b"HashAlgorithm") {
                cx.report(new, "`Rfc2898DeriveBytes` uses SHA-1 without an explicit hash algorithm").emit();
            }
        }
    }
}
