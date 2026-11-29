use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, EQ, EQ2, NEQ};

use super::info;
use crate::syntax::{binary, is_null};

/// `x = NULL` is never true: comparing with NULL gives unknown, whatever `x` holds, and so
/// does `x <> NULL`. `IS NULL` and `IS NOT NULL` ask what was meant.
///
/// SQL Server's `SET ANSI_NULLS OFF` makes `= NULL` work as `IS NULL`; a file that turns it
/// off is left alone. The fix writes `IS NULL` or `IS NOT NULL` for a NULL on the right; it
/// is unsafe, since the result changes for the rows where the column is NULL, which is the
/// point of the fix.
pub(crate) struct NullComparison(RuleInfo);

impl NullComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-comparison",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a value is compared with NULL using `=` or `<>`, which is never true",
        ))
    }
}

impl Default for NullComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if ansi_nulls_off(cx.text()) {
            return;
        }
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            let op = b.op.kind();
            if op != EQ && op != EQ2 && op != NEQ {
                continue;
            }
            let right_null = is_null(b.right);
            if !right_null && !is_null(b.left) {
                continue;
            }
            let test = if op == NEQ { "IS NOT NULL" } else { "IS NULL" };
            let written = String::from_utf8_lossy(b.op.text()).into_owned();
            let mut report = super::report(cx, node, format!("`{written} NULL` is never true; use `{test}`"));
            if right_null {
                let start = b.op.text_range().start;
                let end = b.right.text_range().end;
                let edit = Edit { span: Span::new(start, end), replacement: test.to_owned() };
                report = report.fix(Applicability::Unsafe, format!("write `{test}`"), vec![edit]);
            }
            report.emit();
        }
    }
}

/// Whether a script turns off SQL Server's standard NULL comparisons.
fn ansi_nulls_off(text: &str) -> bool {
    // Most scripts never name the setting; only those are split into words.
    if !text.as_bytes().windows(10).any(|w| w.eq_ignore_ascii_case(b"ansi_nulls")) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    lower
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(3)
        .any(|w| w[0] == "set" && w[1] == "ansi_nulls" && w[2].starts_with("off"))
}
