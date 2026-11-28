use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// RSA and DSA keys shorter than 2048 bits can be factored or broken with resources that
/// are within reach today, so signatures made with them can be forged and data encrypted
/// with them read.
///
/// Reported are calls of Node's `generateKeyPair` and `generateKeyPairSync` for `"rsa"`,
/// `"rsa-pss"` or `"dsa"` whose `modulusLength` is a literal below 2048.
pub(crate) struct WeakKeySize(RuleInfo);

impl WeakKeySize {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-key-size",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA or DSA key pair is generated with fewer than 2048 bits",
        ))
    }
}

impl Default for WeakKeySize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakKeySize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["generateKeyPair", "generateKeyPairSync"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["generateKeyPair", "generateKeyPairSync"]) {
            let args = calls::args(call);
            let kind = args.first().and_then(|k| calls::string(*k));
            if !kind.is_some_and(|k| matches!(k.as_str(), "rsa" | "rsa-pss" | "dsa")) {
                continue;
            }
            let Some(length) = args.get(1).and_then(|o| calls::property(*o, "modulusLength")) else {
                continue;
            };
            if let Some(Constant::Number(bits)) = constant(length)
                && bits < 2048.0
            {
                cx.report(length, format!("a key of {bits} bits is too short; use at least 2048")).emit();
            }
        }
    }
}
