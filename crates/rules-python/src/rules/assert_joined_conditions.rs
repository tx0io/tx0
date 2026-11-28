use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, ASSERT_STMT, BINARY_EXPR, FUNCTION_DEF};
use tx0_rule::{Context, Rule};

use crate::pytest::is_test;
use crate::syntax::unparen;

use super::info;

/// `assert a and b` fails with one message for both conditions; two `assert` statements tell
/// at once which condition broke. Checked are functions whose names start with `test`.
pub(crate) struct AssertJoinedConditions(RuleInfo);

impl AssertJoinedConditions {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-joined-conditions",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test asserts several conditions joined with `and`, so a failure does not say which one was false",
        ))
    }
}

impl Default for AssertJoinedConditions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertJoinedConditions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains(" and ") {
            return;
        }
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child().map(unparen) else { continue };
            if test.kind() != BINARY_EXPR || !test.child_tokens().any(|t| t.kind() == AND_KW) {
                continue;
            }
            if stmt.ancestors().find(|a| a.kind() == FUNCTION_DEF).is_some_and(is_test) {
                cx.report(stmt, "one `assert` per condition shows which one failed").emit();
            }
        }
    }
}
