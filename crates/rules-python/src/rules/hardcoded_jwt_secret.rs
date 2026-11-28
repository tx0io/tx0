use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// With a symmetric algorithm the same key signs and verifies tokens, so a key in the source
/// lets anyone who reads it mint valid tokens. Checked are `jwt.encode` and `jwt.decode` of
/// `PyJWT` given a non-empty string literal as the key.
pub(crate) struct HardcodedJwtSecret(RuleInfo);

impl HardcodedJwtSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-jwt-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a JSON Web Token is signed or checked with a key written in the source",
        ))
    }
}

impl Default for HardcodedJwtSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedJwtSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("jwt") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["jwt.encode", "jwt.decode"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(key) = args.get(1, "key").map(unparen) else { continue };
            if string_value(key).is_some_and(|v| !v.value.is_empty()) {
                cx.report(key, "the token key is written in the source").emit();
            }
        }
    }
}
