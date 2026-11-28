use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `IvParameterSpec(byteArrayOf(0, 1, 2, ...))` or
/// `IvParameterSpec("0000000000000000".toByteArray())` uses the same vector for every message,
/// so equal messages encrypt equally, and in modes such as GCM reuse breaks the encryption
/// outright. A fresh random vector per message, sent with it, is needed.
pub(crate) struct ConstantIv(RuleInfo);

impl ConstantIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-initialization-vector",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "an initialization vector is written in the code, so every encryption reuses it",
        ))
    }
}

impl Default for ConstantIv {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || !matches!(call.name(), Some("IvParameterSpec" | "GCMParameterSpec"))
            {
                continue;
            }
            let position = usize::from(call.name() == Some("GCMParameterSpec"));
            let Some(arg) = call.args().get(position).copied() else { continue };
            if !constant_bytes(arg) {
                continue;
            }
            cx.report(arg, "the initialization vector is a constant")
                .note("generate a random vector for each message")
                .emit();
        }
    }
}

/// Whether an expression is bytes written in the code: `byteArrayOf` with literal elements, a
/// literal string's `toByteArray()`, or `ByteArray(n)`, which is all zeros.
pub(crate) fn constant_bytes(expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    match call.name() {
        Some("byteArrayOf") => {
            call.callee.kind() == NAME_REF && call.args().iter().all(|a| int_value(*a).is_some())
        }
        Some("ByteArray") => call.callee.kind() == NAME_REF && call.lambdas().is_empty(),
        Some("toByteArray" | "getBytes") => {
            call.receiver().is_some_and(|r| string_value(unparen(r)).is_some())
        }
        _ => false,
    }
}
