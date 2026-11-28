use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BETWEEN_EXPR, BINARY_EXPR, EQ, GT, GT_EQ, LT, LT_EQ, NEQ, STRING};

use super::info;
use crate::syntax::{binary, string_value};

/// A date written as `'01/02/2024'` or `'01-02-2024'` is read as the first of February or
/// the second of January depending on the language or date settings of the session.
/// `'2024-02-01'` (or `'20240201'` in SQL Server) reads the same everywhere.
pub(crate) struct AmbiguousDateLiteral(RuleInfo);

impl AmbiguousDateLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "ambiguous-date-literal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a date literal in day-month or month-day order is read differently by session settings",
        ))
    }
}

impl Default for AmbiguousDateLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AmbiguousDateLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut literals = Vec::new();
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if [EQ, NEQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind()) {
                literals.extend([b.left, b.right]);
            }
        }
        for node in cx.nodes_of(BETWEEN_EXPR) {
            literals.extend(node.children().skip(1));
        }
        for literal in literals {
            let Some(value) = string_value(literal) else { continue };
            if literal.first_token().is_some_and(|t| t.kind() == STRING) && ambiguous(&value) {
                super::report(
                    cx,
                    literal,
                    "this date reads differently by session settings; write it as YYYY-MM-DD",
                )
                .emit();
            }
        }
    }
}

/// Whether a string is a date `dd/mm/yyyy` or `mm-dd-yyyy` where both readings are valid.
fn ambiguous(value: &str) -> bool {
    let date = value.split_whitespace().next().unwrap_or("");
    let parts: Vec<&str> = date.split(['/', '-', '.']).collect();
    let [a, b, year] = parts.as_slice() else { return false };
    let number = |s: &str| (1..=2).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    if !number(a) || !number(b) || year.len() != 4 || !year.bytes().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let (Ok(x), Ok(y)) = (a.parse::<u32>(), b.parse::<u32>()) else { return false };
    (1..=12).contains(&x) && (1..=12).contains(&y) && x != y
}
