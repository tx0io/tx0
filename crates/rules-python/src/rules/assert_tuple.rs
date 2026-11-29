use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{ASSERT_STMT, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;

/// `assert (x > 0, "x must be positive")`: the parentheses make the condition and the
/// message one tuple, and a tuple that is not empty is always true, so the assertion never
/// fails. `CPython` warns about it when it compiles it.
///
/// For a pair, the fix removes the parentheses so that the second element becomes the
/// message. It is unsafe, since the assertion then starts to check its condition.
pub(crate) struct AssertTuple(RuleInfo);

impl AssertTuple {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-tuple",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion tests a tuple, which is always true",
        ))
    }
}

impl Default for AssertTuple {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertTuple {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSERT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child().filter(|n| n.kind() == TUPLE_EXPR) else { continue };
            let elements: Vec<SyntaxNode<'_>> = test.children().collect();
            if elements.is_empty() {
                continue;
            }
            let fixed = match elements.as_slice() {
                [condition, message] if stmt.children().count() == 1 => {
                    Some(format!("{}, {}", cx.text_of(*condition), cx.text_of(*message)))
                }
                _ => None,
            };
            let mut report = cx
                .report(test, "this assertion never fails, since a tuple that is not empty is true")
                .note("without the parentheses, the second element would be the message");
            if let Some(fixed) = fixed {
                report =
                    report.fix(Applicability::Unsafe, "remove the parentheses", vec![replace(test, fixed)]);
            }
            report.emit();
        }
    }
}
