use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, operation, unparen};

/// `assertTrue(a.equals(b))` fails with "expected true but was false", where
/// `assertEquals(a, b)` shows both values. Likewise for `x == null` and `assertNull`, and
/// for `a == b` and `assertSame`.
///
/// Reported is `assertTrue` or `assertFalse` whose condition is a call of `equals`, a
/// comparison with `null`, or a comparison with `==` or `!=`.
pub(crate) struct GenericAssertionForSpecific(RuleInfo);

impl GenericAssertionForSpecific {
    pub(crate) fn new() -> Self {
        Self(info(
            "generic-assertion-for-specific",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`assertTrue` or `assertFalse` checks an equality, nullness or identity that a dedicated assertion reports with both values",
        ))
    }
}

impl Default for GenericAssertionForSpecific {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GenericAssertionForSpecific {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["assertTrue", "assertFalse"]) {
            let Some(condition) = call.arguments().last().map(unparen) else { continue };
            let message = if Call::of(condition).is_some_and(|c| c.named("equals") && c.arg_count() == 1) {
                Some("`assertEquals` or `assertNotEquals` would show both values")
            } else if let Some(op) = operation(condition).filter(|o| o.operator == "==" || o.operator == "!=")
            {
                let null = [op.left, op.right].iter().any(|s| unparen(*s).text() == b"null");
                Some(if null {
                    "`assertNull` or `assertNotNull` says this directly"
                } else {
                    "`assertSame` or `assertNotSame` would show both values"
                })
            } else {
                None
            };
            if let Some(message) = message {
                found.push((node, message));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
