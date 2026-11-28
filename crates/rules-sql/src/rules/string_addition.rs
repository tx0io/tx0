use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{BINARY_EXPR, PLUS};

use super::info;
use crate::syntax::{binary, dialect, string_value};

/// `'a' + 'b'` concatenates only in SQL Server. MySQL and SQLite convert both strings to
/// numbers and add them, giving 0 for most text, and PostgreSQL and Oracle reject or
/// misread it. `||` or `CONCAT` concatenates.
pub(crate) struct StringAddition(RuleInfo);

impl StringAddition {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-addition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "two strings are joined with `+` in a dialect where `+` adds numbers",
        ))
    }
}

impl Default for StringAddition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringAddition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if matches!(dialect(cx.tree().root()), Dialect::TSql | Dialect::Ansi) {
            return;
        }
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if b.op.kind() != PLUS {
                continue;
            }
            let text = |n| string_value(n).is_some_and(|v| v.parse::<f64>().is_err());
            if text(b.left) && text(b.right) {
                super::report(cx, node, "`+` adds numbers here; use `||` or `CONCAT` to join strings").emit();
            }
        }
    }
}
