use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::NEW_EXPR;

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// A key in the Android `KeyStore` cannot be extracted, but it can be used by the app at any
/// time. `setUserAuthenticationRequired(true)` makes each use wait for the user to unlock
/// the device or confirm with a fingerprint.
///
/// Reported is `build()` on a chain that starts at `new KeyGenParameterSpec.Builder(...)`
/// and does not call `setUserAuthenticationRequired(true)`.
pub(crate) struct KeystoreKeyWithoutAuthentication(RuleInfo);

impl KeystoreKeyWithoutAuthentication {
    pub(crate) fn new() -> Self {
        Self(info(
            "keystore-key-usable-unattended",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-522"],
            "a key of the Android KeyStore is created without requiring user authentication, so any code running as the app can use it",
        ))
    }
}

impl Default for KeystoreKeyWithoutAuthentication {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeystoreKeyWithoutAuthentication {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["build"]) {
            let mut current = call.receiver.map(unparen);
            let mut required = false;
            let mut rooted = false;
            while let Some(expr) = current {
                if expr.kind() == NEW_EXPR {
                    rooted = expr
                        .child(tx0_java::kind::CLASS_TYPE)
                        .is_some_and(|t| t.text().ends_with(b"KeyGenParameterSpec.Builder"));
                    break;
                }
                let Some(inner) = Call::of(expr) else { break };
                if inner.named("setUserAuthenticationRequired")
                    && inner.arguments().next().is_some_and(|a| a.text() == b"true")
                {
                    required = true;
                }
                current = inner.receiver.map(unparen);
            }
            if rooted && !required {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this key can be used without the user authenticating").emit();
        }
    }
}
