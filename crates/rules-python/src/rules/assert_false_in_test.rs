use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSERT_STMT, FUNCTION_DEF};
use tx0_rule::{Context, Rule};

use crate::api::{Keyword, keyword_constant};
use crate::pytest::is_test;

use super::info;

/// `assert False` reports only `assert False` and disappears when Python runs with `-O`.
/// `pytest.fail("reason")` or `self.fail("reason")` always fails and says why.
pub(crate) struct AssertFalseInTest(RuleInfo);

impl AssertFalseInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-false-in-test",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test fails on purpose with `assert False`, where `pytest.fail` or `self.fail` says so with a reason",
        ))
    }
}

impl Default for AssertFalseInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertFalseInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("assert False") {
            return;
        }
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child() else { continue };
            if keyword_constant(test) != Some(Keyword::False) {
                continue;
            }
            if stmt.ancestors().find(|a| a.kind() == FUNCTION_DEF).is_some_and(is_test) {
                cx.report(
                    stmt,
                    "`assert False` vanishes under `-O`; `pytest.fail` or `self.fail` always fails",
                )
                .emit();
            }
        }
    }
}
