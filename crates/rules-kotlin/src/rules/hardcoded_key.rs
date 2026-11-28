use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SecretKeySpec("my-secret-key-12".toByteArray(), "AES")` puts the key in the source and in
/// every build, where anyone with either can decrypt. Keys belong in a key store or the
/// environment.
pub(crate) struct HardcodedKey(RuleInfo);

impl HardcodedKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-crypto-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-321"],
            "a secret key is built from bytes written in the code",
        ))
    }
}

impl Default for HardcodedKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || call.name() != Some("SecretKeySpec") {
                continue;
            }
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(inner) = Call::of(unparen(arg)) else { continue };
            let written = match inner.name() {
                Some("toByteArray" | "getBytes") => {
                    inner.receiver().is_some_and(|r| string_value(unparen(r)).is_some())
                }
                Some("byteArrayOf") => {
                    inner.callee.kind() == NAME_REF
                        && !inner.args().is_empty()
                        && inner.args().iter().all(|a| int_value(*a).is_some())
                }
                _ => false,
            };
            if !written {
                continue;
            }
            cx.report(arg, "the key is written in the code")
                .note("load keys from a key store or the environment")
                .emit();
        }
    }
}
