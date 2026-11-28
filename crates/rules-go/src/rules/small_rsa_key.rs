use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value};

/// `rsa.GenerateKey(rand.Reader, 1024)`: RSA keys below 2048 bits are within reach of
/// factoring with enough resources, and NIST no longer allows them. 2048 bits is the
/// minimum, 3072 or more for keys that must stay safe for long.
///
/// The size must be an integer literal below 2048 passed to `GenerateKey` or
/// `GenerateMultiPrimeKey` of `crypto/rsa`, resolved through the imports. Tests often
/// use small keys for speed; findings there are as expected.
pub(crate) struct SmallRsaKey(RuleInfo);

impl SmallRsaKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "small-rsa-key",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA key is generated with fewer than 2048 bits",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["crypto/rsa"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/rsa") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let bits = match (called(&scopes, call), args.as_slice()) {
                (Some((b"crypto/rsa", b"GenerateKey")), [_, bits])
                | (Some((b"crypto/rsa", b"GenerateMultiPrimeKey")), [_, _, bits]) => *bits,
                _ => continue,
            };
            let Some(size) = int_value(bits).filter(|&b| b < 2048) else { continue };
            cx.report(bits, format!("an RSA key of {size} bits is too small"))
                .note("use at least 2048 bits")
                .emit();
        }
    }
}
