use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;

/// `BiometricPrompt.authenticate(info)` reports success through a callback; nothing ties it
/// to a secret. Passing a `CryptoObject` makes the `KeyStore` unlock a key only after a real
/// match, so a hooked callback gains nothing.
///
/// Reported is `authenticate` with one argument on a variable declared as
/// `BiometricPrompt`.
pub(crate) struct BiometricWithoutCrypto(RuleInfo);

impl BiometricWithoutCrypto {
    pub(crate) fn new() -> Self {
        Self(info(
            "biometric-without-crypto",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-287"],
            "a biometric prompt authenticates without a crypto object, so its success is a flag that tampered code can fake",
        ))
    }
}

impl Default for BiometricWithoutCrypto {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BiometricWithoutCrypto {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["authenticate"]) {
            let declared = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .and_then(crate::decl::simple_name);
            if call.arg_count() == 1 && declared == Some(b"BiometricPrompt") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this authentication is not bound to a key").emit();
        }
    }
}
