use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, JSX_ATTRIBUTE, NEW_EXPR};

use super::info;
use crate::jsx::{attribute_name, expression_value};

/// React matches list elements between renders by their `key`. A key from `Math.random()`,
/// a fresh UUID or the current time is new on every render, so React throws away every
/// element and its state and creates them again.
///
/// Reported are `key` attributes whose value calls `Math.random`, `Date.now`,
/// `crypto.randomUUID`, `uuid`, `uuidv4`, `nanoid` or `v4`, or creates a `Date`.
pub(crate) struct RandomKey(RuleInfo);

impl RandomKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a list element's `key` is a random value or the time, which differs on every render",
        ))
    }
}

impl Default for RandomKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("key") {
            return;
        }
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if attribute_name(attr).as_deref() != Some("key") {
                continue;
            }
            let Some(value) = expression_value(attr) else { continue };
            let random = std::iter::once(value).chain(value.descendants()).any(|n| {
                if n.kind() == NEW_EXPR {
                    return crate::syntax::callee(n).is_some_and(|c| c.text() == b"Date");
                }
                if n.kind() != CALL_EXPR {
                    return false;
                }
                let Some(c) = crate::syntax::callee(n) else { return false };
                matches!(
                    c.text(),
                    b"Math.random"
                        | b"Date.now"
                        | b"crypto.randomUUID"
                        | b"uuid"
                        | b"uuidv4"
                        | b"nanoid"
                        | b"v4"
                        | b"uuid.v4"
                )
            });
            if random {
                cx.report(attr, "this key is new on every render, so React recreates the element each time")
                    .emit();
            }
        }
    }
}
