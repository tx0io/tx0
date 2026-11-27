use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `SecureRandom(byteArrayOf(1, 2, 3))` or `random.setSeed(42)` with a constant makes the
/// numbers reproducible, which is what an attacker needs. A `SecureRandom` seeds itself from
/// the system when left alone.
pub(crate) struct PredictableSeed(RuleInfo);

impl PredictableSeed {
    pub(crate) fn new() -> Self {
        Self(info(
            "seeded-secure-random",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-336"],
            "a `SecureRandom` is seeded with a constant, which makes its output predictable",
        ))
    }
}

impl Default for PredictableSeed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableSeed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(arg) = call.args().first().copied() else { continue };
            let constant = int_value(arg).is_some() || constant_seed(arg);
            let seeded = match call.name() {
                Some("SecureRandom") => call.callee.kind() == NAME_REF && constant_seed(arg),
                Some("setSeed") => {
                    constant
                        && call.receiver().is_some_and(|r| text(r).to_ascii_lowercase().contains("secure"))
                }
                _ => false,
            };
            if !seeded {
                continue;
            }
            cx.report(arg, "the secure random generator is seeded with a constant")
                .note("let it seed itself")
                .emit();
        }
    }
}

/// Bytes written in the code, as a seed.
fn constant_seed(expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    match call.name() {
        Some("byteArrayOf") => call.args().iter().all(|a| int_value(*a).is_some()),
        Some("toByteArray" | "getBytes") => {
            call.receiver().is_some_and(|r| string_value(unparen(r)).is_some())
        }
        _ => false,
    }
}
