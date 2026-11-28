use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALTER_ACTION, COLUMN_CONSTRAINT, COLUMN_DEF, DEFAULT_KW, NOT_KW};

use super::info;
use crate::scope::contains_word;

/// `ALTER TABLE t ADD c INT NOT NULL` without a default fails on a table that has rows,
/// since the existing rows would get NULL in a column that forbids it. A default, or
/// adding the column as nullable, filling it, then adding the constraint, works on any
/// table.
pub(crate) struct NotNullColumnWithoutDefault(RuleInfo);

impl NotNullColumnWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-null-column-without-default",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `NOT NULL` column without a default is added to an existing table",
        ))
    }
}

impl Default for NotNullColumnWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotNullColumnWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for action in cx.nodes_of(ALTER_ACTION) {
            for column in action.children().filter(|c| c.kind() == COLUMN_DEF) {
                let constraints: Vec<_> =
                    column.children().filter(|c| c.kind() == COLUMN_CONSTRAINT).collect();
                let not_null = constraints.iter().any(|c| c.child_token(NOT_KW).is_some());
                let default = constraints.iter().any(|c| c.child_token(DEFAULT_KW).is_some());
                let text = column.text();
                let generated =
                    ["identity", "generated", "serial", "bigserial", "smallserial", "auto_increment", "as"]
                        .iter()
                        .any(|w| contains_word(text, w.as_bytes()));
                if not_null && !default && !generated {
                    let name = column
                        .first_token()
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                        .unwrap_or_default();
                    super::report(
                        cx,
                        column,
                        format!("adding `{name}` as `NOT NULL` without a default fails on a table with rows"),
                    )
                    .emit();
                }
            }
        }
    }
}
