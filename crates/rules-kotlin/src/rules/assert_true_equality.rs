use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// When `assertTrue(a == b)` fails it says only that the condition was false.
/// `assertEquals(b, a)` reports both values.
pub(crate) struct AssertTrueEquality(RuleInfo);

impl AssertTrueEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-true-with-comparison",
            Tier::Strict,
            Level::Warning,
            &["test", "style"],
            "`assertTrue(a == b)` hides the two values that a failed comparison would show",
        ))
    }
}

impl Default for AssertTrueEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertTrueEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let better = match call.name() {
                Some("assertTrue") => "assertEquals",
                Some("assertFalse") => "assertNotEquals",
                _ => continue,
            };
            let Some(condition) = call.args().first().map(|a| unparen(*a)) else { continue };
            if condition.kind() != BINARY_EXPR || operator(condition).is_none_or(|op| op.kind() != EQ2) {
                continue;
            }
            cx.report(condition, format!("`{better}` would show both values when this fails")).emit();
        }
    }
}
