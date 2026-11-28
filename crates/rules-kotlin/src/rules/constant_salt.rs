use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A salt makes the same password hash differently for each user. A salt written in the code
/// is the same for everyone, so one precomputed table covers all of them. Reported for the
/// salt argument of `PBEKeySpec` when it is a string literal turned into bytes or a
/// `byteArrayOf` of literals.
pub(crate) struct ConstantSalt(RuleInfo);

impl ConstantSalt {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-salt",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-760"],
            "a password is hashed or a key derived with a salt written in the code",
        ))
    }
}

impl Default for ConstantSalt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantSalt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("PBEKeySpec") || call.arg_count() < 2 {
                continue;
            }
            let Some(salt) = call.arg(1, "salt") else { continue };
            if !constant_bytes(salt) {
                continue;
            }
            cx.report(salt, "the salt is written in the code, so it is the same for every password")
                .note("generate a random salt per password with `SecureRandom` and store it with the hash")
                .emit();
        }
    }
}

/// `"text".toByteArray()`, `"text".encodeToByteArray()` or `byteArrayOf(1, 2, 3)`.
fn constant_bytes(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(node)) else { return false };
    match call.name() {
        Some("toByteArray" | "encodeToByteArray" | "getBytes") => {
            call.receiver().is_some_and(|r| string_value(r).is_some())
        }
        Some("byteArrayOf") => {
            call.arg_count() > 0
                && call.args().iter().all(|a| is_literal(*a, &[INT_LITERAL]) || int_value(*a).is_some())
        }
        _ => false,
    }
}
