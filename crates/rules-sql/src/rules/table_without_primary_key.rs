use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CREATE_TABLE_STMT, OBJECT_NAME, TABLE_ELEMENTS};

use super::info;
use crate::scope::Catalog;
use crate::syntax::parts;

/// A table without a primary key has no column that identifies a row, so duplicates go
/// unnoticed, rows cannot be updated reliably by key, and replication tools may refuse the
/// table. A primary key added later in the same file counts.
pub(crate) struct TableWithoutPrimaryKey(RuleInfo);

impl TableWithoutPrimaryKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "table-without-primary-key",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a table is created without a primary key",
        ))
    }
}

impl Default for TableWithoutPrimaryKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TableWithoutPrimaryKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let catalog = cx.shared(Catalog::new);
        for create in cx.nodes_of(CREATE_TABLE_STMT) {
            if create.child(TABLE_ELEMENTS).is_none() {
                continue;
            }
            let Some(name) = create.child(OBJECT_NAME) else { continue };
            let Some(last) = parts(name).pop() else { continue };
            if last.starts_with('#') || last.starts_with('@') {
                continue;
            }
            let text = cx.text_of(create).to_ascii_lowercase();
            if text.contains("temporary") || text.contains(" temp ") {
                continue;
            }
            if catalog.table(&last).is_some_and(|t| !t.primary_key) {
                super::report(cx, name, format!("the table `{last}` has no primary key")).emit();
            }
        }
    }
}
