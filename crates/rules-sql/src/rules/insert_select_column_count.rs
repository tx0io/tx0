use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_LIST, INSERT_STMT, SELECT_ITEM, SELECT_LIST, SELECT_STMT, STAR_EXPR};

use super::info;
use crate::syntax::query_specs;

/// `INSERT INTO t (a, b) SELECT x FROM s`: the query returns another number of columns than
/// the column list names, which the database rejects.
pub(crate) struct InsertSelectColumnCount(RuleInfo);

impl InsertSelectColumnCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "insert-select-column-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the query of an `INSERT ... SELECT` returns a different number of columns than the column list names",
        ))
    }
}

impl Default for InsertSelectColumnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsertSelectColumnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for insert in cx.nodes_of(INSERT_STMT) {
            let (Some(columns), Some(query)) = (insert.child(COLUMN_LIST), insert.child(SELECT_STMT)) else {
                continue;
            };
            let expected = columns.children().count();
            for spec in query_specs(query) {
                let Some(list) = spec.child(SELECT_LIST) else { continue };
                let items: Vec<_> = list.children().filter(|i| i.kind() == SELECT_ITEM).collect();
                if items.is_empty()
                    || items.iter().any(|i| i.first_child().is_some_and(|e| e.kind() == STAR_EXPR))
                {
                    continue;
                }
                if items.len() != expected {
                    super::report(
                        cx,
                        list,
                        format!("the query returns {} columns for {expected} listed columns", items.len()),
                    )
                    .emit();
                }
            }
        }
    }
}
