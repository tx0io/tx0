use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SecureRandom.getInstance("SHA1PRNG")` gives a generator that becomes deterministic when it
/// is seeded before use, and its implementations have had flaws on Android. `SecureRandom()`
/// picks the strongest source of the platform.
pub(crate) struct Sha1prngRandom(RuleInfo);

impl Sha1prngRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "sha1prng-secure-random",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "a `SecureRandom` is requested with the `SHA1PRNG` algorithm, whose output can be predictable when seeded",
        ))
    }
}

impl Default for Sha1prngRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Sha1prngRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("getInstance")
                || !call.receiver().is_some_and(|r| names(r, "SecureRandom"))
            {
                continue;
            }
            let Some(algorithm) = call.args().first().copied() else { continue };
            if !string_value(algorithm).is_some_and(|a| a.eq_ignore_ascii_case("SHA1PRNG")) {
                continue;
            }
            cx.report(algorithm, "`SHA1PRNG` can give predictable numbers")
                .note("use `SecureRandom()`")
                .emit();
        }
    }
}
