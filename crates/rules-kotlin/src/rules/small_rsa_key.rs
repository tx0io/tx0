use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `generator.initialize(1024)` for RSA or DSA gives keys within reach of current factoring,
/// which standards no longer allow. 2048 bits is the minimum, 3072 for use beyond 2030.
pub(crate) struct SmallRsaKey(RuleInfo);

impl SmallRsaKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "short-rsa-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA or DSA key pair generator is set to fewer than 2048 bits",
        ))
    }
}

impl Default for SmallRsaKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmallRsaKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("initialize") {
                continue;
            }
            let Some(receiver) = call.receiver().map(unparen) else { continue };
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(bits) = int_value(arg) else { continue };
            if !(256..2048).contains(&bits) {
                continue;
            }
            if !generator_for_rsa(receiver, &scopes) {
                continue;
            }
            cx.report(arg, format!("{bits}-bit keys are too short")).note("use at least 2048 bits").emit();
        }
    }
}

/// Whether the receiver is `KeyPairGenerator.getInstance("RSA")`, or a variable initialized with
/// it, for RSA or DSA.
fn generator_for_rsa(receiver: SyntaxNode<'_>, scopes: &Scopes<'_>) -> bool {
    let rsa = |call: Call<'_>| {
        call.name() == Some("getInstance")
            && call.receiver().is_some_and(|r| names(r, "KeyPairGenerator"))
            && call
                .args()
                .first()
                .and_then(|a| string_value(unparen(*a)))
                .is_some_and(|a| matches!(a, "RSA" | "DSA"))
    };
    if let Some(call) = Call::of(receiver) {
        return rsa(call);
    }
    if receiver.kind() != NAME_REF {
        return false;
    }
    scopes
        .var_of(receiver)
        .filter(|v| !v.mutable)
        .and_then(|v| initializer(scopes.node(v.decl)))
        .and_then(|i| Call::of(unparen(i)))
        .is_some_and(rsa)
}
