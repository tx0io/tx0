use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_CALL, NEW_EXPR};

use super::test_code::test_methods;
use crate::syntax::Call;

/// A test that reads the current time can fail at midnight, at the end of a month or on a
/// slow machine. A fixed `Clock` passed to the code under test makes the time part of the
/// test's input.
///
/// Reported is `System.currentTimeMillis()`, `System.nanoTime()`, `now()` of the
/// `java.time` classes without arguments and `new Date()` inside a test method.
pub(crate) struct ClockInTest(RuleInfo);

impl ClockInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "clock-in-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test reads the system clock, so its outcome can depend on when it runs",
        ))
    }
}

impl Default for ClockInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClockInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in test_methods(cx) {
            for node in method.descendants() {
                let clock = if node.kind() == METHOD_CALL {
                    Call::of(node).is_some_and(|c| {
                        let r = c.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
                        ((c.named("currentTimeMillis") || c.named("nanoTime")) && r == b"System")
                            || (c.named("now")
                                && c.arg_count() == 0
                                && matches!(
                                    r,
                                    b"Instant"
                                        | b"LocalDateTime"
                                        | b"LocalDate"
                                        | b"LocalTime"
                                        | b"ZonedDateTime"
                                        | b"OffsetDateTime"
                                ))
                    })
                } else if node.kind() == NEW_EXPR {
                    node.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name) == Some(b"Date")
                        && node.child(tx0_java::kind::ARG_LIST).is_some_and(|a| a.first_child().is_none())
                } else {
                    false
                };
                if clock {
                    found.push(node);
                }
            }
        }
        for node in found {
            cx.report(node, "this test reads the system clock").emit();
        }
    }
}
