use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_DEF, CREATE_TABLE_STMT, DATA_TYPE};

use super::info;
use crate::syntax::normalize;

/// A text column named `password` is usually where passwords are kept as they are typed,
/// readable by anyone who can read the table or a backup of it. A column for a salted
/// hash says what it holds in its name.
pub(crate) struct PlaintextPasswordColumn(RuleInfo);

impl PlaintextPasswordColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "plaintext-password-column",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-256"],
            "a table has a text column named as a password, which suggests passwords stored as typed",
        ))
    }
}

impl Default for PlaintextPasswordColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PlaintextPasswordColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for column in cx.nodes_of(COLUMN_DEF) {
            if column.ancestors().all(|a| a.kind() != CREATE_TABLE_STMT) {
                continue;
            }
            let Some(name) = column.first_token().map(|t| normalize(t.text())) else { continue };
            if !matches!(name.as_str(), "password" | "passwd" | "pwd" | "user_password" | "pass_word") {
                continue;
            }
            let Some(data_type) = column
                .child(DATA_TYPE)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .map(|t| normalize(t.text()))
            else {
                continue;
            };
            if [
                "varchar",
                "char",
                "text",
                "nvarchar",
                "nchar",
                "varchar2",
                "nvarchar2",
                "character",
                "string",
                "clob",
            ]
            .contains(&data_type.as_str())
            {
                super::report(
                    cx,
                    column,
                    format!("the column `{name}` may hold passwords as typed; store a salted hash"),
                )
                .emit();
            }
        }
    }
}
