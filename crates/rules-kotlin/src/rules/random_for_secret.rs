use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `java.util.Random` and `kotlin.random.Random` are fast but predictable: a few outputs give
/// away the rest. A value named like a token, password, salt, nonce or key that is drawn from
/// them can be guessed. `SecureRandom` is made for that.
pub(crate) struct RandomForSecret(RuleInfo);

impl RandomForSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-random-for-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-330"],
            "a token, password or key is made from a random generator that is not cryptographically secure",
        ))
    }
}

impl Default for RandomForSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomForSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            let Some(name) = name_of(decl) else { continue };
            let lower = name.to_ascii_lowercase();
            let secret = ["token", "password", "secret", "salt", "nonce", "otp", "apikey", "sessionid"]
                .iter()
                .any(|w| lower.contains(w));
            if !secret {
                continue;
            }
            let Some(value) = initializer(decl) else { continue };
            let weak = std::iter::once(value).chain(value.descendants()).filter_map(Call::of).find(|c| {
                c.name().is_some_and(|n| n.starts_with("next"))
                    && c.receiver().is_some_and(|r| {
                        names(r, "Random")
                            || Call::of(unparen(r))
                                .is_some_and(|m| m.name() == Some("Random") && m.callee.kind() == NAME_REF)
                    })
            });
            let Some(weak) = weak else { continue };
            cx.report(weak.node, format!("`{name}` is drawn from a predictable generator"))
                .note("use `SecureRandom`")
                .emit();
        }
    }
}
