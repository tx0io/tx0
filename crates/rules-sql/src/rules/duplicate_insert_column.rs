use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_LIST, INSERT_STMT};

use super::info;
use crate::syntax::parts;

/// `INSERT INTO t (a, b, a)`: a column is listed twice, which the databases reject, and
/// which means another column was meant.
pub(crate) struct DuplicateInsertColumn(RuleInfo);

impl DuplicateInsertColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-insert-column",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the column list of an `INSERT` names a column twice",
        ))
    }
}

impl Default for DuplicateInsertColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateInsertColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for insert in cx.nodes_of(INSERT_STMT) {
            let Some(list) = insert.child(COLUMN_LIST) else { continue };
            let mut seen: Vec<Vec<String>> = Vec::new();
            for column in list.children() {
                let name = parts(column);
                if seen.contains(&name) {
                    let text = String::from_utf8_lossy(column.text()).into_owned();
                    super::report(cx, column, format!("column `{text}` is listed twice")).emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}
