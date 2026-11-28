use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::ARRAY_EXPR;

use super::{info, testing};
use crate::syntax::{arguments, may_vary, same_tokens};

/// Each row of a `test.each` table runs the test once. A repeated row adds a second run of
/// the same case and often stands where another case was meant.
///
/// Reported are rows of `each` tables that consist of the same tokens as an earlier row,
/// when the row contains no call.
pub(crate) struct DuplicateTestTableRow(RuleInfo);

impl DuplicateTestTableRow {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-test-table-row",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a table of test cases lists the same row twice",
        ))
    }
}

impl Default for DuplicateTestTableRow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateTestTableRow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            let Some(table) = found.table else { continue };
            let Some(rows) = arguments(table).first().copied().filter(|r| r.kind() == ARRAY_EXPR) else {
                continue;
            };
            let rows: Vec<_> = rows.children().collect();
            for (i, row) in rows.iter().enumerate() {
                if may_vary(*row) && row.kind() != ARRAY_EXPR && row.kind() != tx0_ts::kind::OBJECT_EXPR {
                    continue;
                }
                if row
                    .descendants()
                    .any(|n| n.kind() == tx0_ts::kind::CALL_EXPR || n.kind() == tx0_ts::kind::NEW_EXPR)
                {
                    continue;
                }
                if rows[..i].iter().any(|r| same_tokens(*r, *row)) {
                    cx.report(*row, "this row repeats an earlier one of the table").emit();
                }
            }
        }
    }
}
