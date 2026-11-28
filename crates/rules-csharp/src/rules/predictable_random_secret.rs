use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{MEMBER_ACCESS, OBJECT_CREATION, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{enclosing_body, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// `System.Random` is a fast generator for simulations; its output can be reconstructed from
/// a few observed values. Secrets need `RandomNumberGenerator`. The rule reports `new
/// Random(...)` and `Random.Shared` used in a method, or stored in a variable, whose name
/// mentions a token, password, secret, salt, nonce, key or one-time code.
pub(crate) struct PredictableRandomSecret(RuleInfo);

impl PredictableRandomSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-random-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "`System.Random` produces a token, password, key, salt or nonce, which an attacker can predict",
        ))
    }
}

impl Default for PredictableRandomSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableRandomSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Random"]) {
            return;
        }
        let creations = cx
            .nodes_of(OBJECT_CREATION)
            .filter(|n| type_child(*n).map(type_text).is_some_and(|t| t == "Random" || t == "System.Random"));
        let shared = cx.nodes_of(MEMBER_ACCESS).filter(|n| n.text() == b"Random.Shared");
        let found: Vec<SyntaxNode<'_>> = creations.chain(shared).collect();
        for node in found {
            let holder =
                node.ancestors().find(|a| a.kind() == VAR_DECLARATOR).map(name_text).unwrap_or_default();
            let member = enclosing_body(node).map(name_text).unwrap_or_default();
            let Some(hint) = [holder, member].into_iter().find(|n| secret_name(n)) else { continue };
            cx.report(node, format!("`System.Random` is predictable, but `{hint}` suggests a secret"))
                .note("use `RandomNumberGenerator`")
                .emit();
        }
    }
}

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["token", "password", "secret", "salt", "nonce", "apikey", "otp", "passcode"]
        .iter()
        .any(|w| lower.contains(w))
}
