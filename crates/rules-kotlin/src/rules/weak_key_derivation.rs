use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The iteration count of `PBEKeySpec` is what makes guessing passwords from a derived key
/// slow. Counts in the hundreds or thousands are cheap to brute-force with current hardware;
/// current guidance for PBKDF2 asks for hundreds of thousands.
pub(crate) struct WeakKeyDerivation(RuleInfo);

impl WeakKeyDerivation {
    pub(crate) fn new() -> Self {
        Self(info(
            "few-key-derivation-iterations",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "a password-based key is derived with fewer than 10,000 iterations",
        ))
    }
}

impl Default for WeakKeyDerivation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakKeyDerivation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("PBEKeySpec") || call.arg_count() < 3 {
                continue;
            }
            let Some(count) = call.arg(2, "iterationCount") else { continue };
            let Some(value) = int_value(count) else { continue };
            if value >= 10_000 {
                continue;
            }
            cx.report(count, format!("{value} iterations make the derived key cheap to brute-force"))
                .note("use at least hundreds of thousands of iterations, or a memory-hard function")
                .emit();
        }
    }
}
