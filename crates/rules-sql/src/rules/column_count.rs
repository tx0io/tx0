use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_DEF, CREATE_TABLE_STMT, OBJECT_NAME, TABLE_ELEMENTS};

use super::info_with;
use crate::syntax::parts;

/// A table with very many columns usually mixes several things that belong in tables of
/// their own. The maximum is the parameter `max`, 60 by default.
pub(crate) struct ColumnCount(RuleInfo);

impl ColumnCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "column-count",
            Tier::Strict,
            &["maintainability"],
            "a table has more columns than the configured maximum",
            &[("max", 60, "the most columns a table may have")],
        ))
    }
}

impl Default for ColumnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ColumnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for create in cx.nodes_of(CREATE_TABLE_STMT) {
            let Some(elements) = create.child(TABLE_ELEMENTS) else { continue };
            let count = elements.children().filter(|c| c.kind() == COLUMN_DEF).count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some(name) = create.child(OBJECT_NAME) else { continue };
            let table = parts(name).join(".");
            super::report(cx, name, format!("`{table}` has {count} columns, more than {max}")).emit();
        }
    }
}
