use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use super::test_code::imports_from;

/// `assertTrue(valid)` fails with "expected true". A message, `assertTrue(valid, "the
/// parsed header is valid")`, says what the test was checking when it failed.
///
/// Reported, in files that import `JUnit`, is `assertTrue`, `assertFalse`, `assertNull` or
/// `assertNotNull` with one argument and `assertEquals`, `assertNotEquals`, `assertSame`
/// or `assertNotSame` with two.
pub(crate) struct AssertionWithoutMessage(RuleInfo);

impl AssertionWithoutMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-junit-assertion",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a JUnit assertion has no message, so its failure says what differed but not what was being checked",
        ))
    }
}

impl Default for AssertionWithoutMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionWithoutMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &[
                "assertTrue",
                "assertFalse",
                "assertNull",
                "assertNotNull",
                "assertEquals",
                "assertNotEquals",
                "assertSame",
                "assertNotSame",
            ],
        ) {
            let unary =
                ["assertTrue", "assertFalse", "assertNull", "assertNotNull"].iter().any(|n| call.named(n));
            let bare = if unary { call.arg_count() == 1 } else { call.arg_count() == 2 };
            if bare && call.receiver.is_none_or(|r| r.text() == b"Assert" || r.text() == b"Assertions") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this assertion has no message").emit();
        }
    }
}
