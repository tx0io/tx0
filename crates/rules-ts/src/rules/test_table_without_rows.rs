use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::ARRAY_EXPR;

use super::{info, testing};
use crate::syntax::arguments;

/// `test.each([])` defines one test per row. With no rows, no test runs and the suite
/// passes without checking anything; usually the table was meant to be filled or comes from
/// a variable that should have been used.
///
/// Reported are `each` calls of tests and suites whose table is an empty array literal.
pub(crate) struct TestTableWithoutRows(RuleInfo);

impl TestTableWithoutRows {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-table-without-rows",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a table of test cases is empty, so the tests it defines never run",
        ))
    }
}

impl Default for TestTableWithoutRows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestTableWithoutRows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            let Some(table) = found.table else { continue };
            let Some(rows) = arguments(table).first().copied().filter(|r| r.kind() == ARRAY_EXPR) else {
                continue;
            };
            if rows.children().next().is_none() {
                cx.report(rows, "this table has no rows, so no test runs").emit();
            }
        }
    }
}
