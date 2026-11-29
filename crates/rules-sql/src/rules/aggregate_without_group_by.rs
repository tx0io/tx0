use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{FROM_CLAUSE, GROUP_BY_CLAUSE, NAME_REF, QUERY_SPEC, SELECT_ITEM, SELECT_LIST};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{contains_aggregate, dialect, is_constant};

/// `SELECT name, COUNT(*) FROM t` without `GROUP BY` mixes one row of totals with a column
/// that has a value per row: PostgreSQL, SQL Server and Oracle reject it, and MySQL and
/// SQLite return the value of an arbitrary row.
pub(crate) struct AggregateWithoutGroupBy(RuleInfo);

impl AggregateWithoutGroupBy {
    pub(crate) fn new() -> Self {
        Self(info(
            "aggregate-without-group-by",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a select list mixes aggregates with plain columns and the query has no `GROUP BY`",
        ))
    }
}

impl Default for AggregateWithoutGroupBy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AggregateWithoutGroupBy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // MySQL and SQLite accept it and pick a value, which is often meant there.
        if matches!(dialect(cx.tree().root()), Dialect::MySql | Dialect::Sqlite) {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            // SQL Server's graph queries aggregate along a path with `WITHIN GROUP (GRAPH PATH)`.
            let graph = cx.text_of(spec).to_ascii_uppercase().contains("GRAPH PATH");
            if spec.child(GROUP_BY_CLAUSE).is_some() || spec.child(FROM_CLAUSE).is_none() || graph {
                continue;
            }
            let Some(list) = spec.child(SELECT_LIST) else { continue };
            let items: Vec<SyntaxNode<'_>> = list
                .children()
                .filter(|i| i.kind() == SELECT_ITEM)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            if !items.iter().any(|e| contains_aggregate(*e)) {
                continue;
            }
            if let Some(plain) = items.iter().find(|e| e.kind() == NAME_REF && !is_constant(**e)) {
                let text = String::from_utf8_lossy(plain.text()).into_owned();
                super::report(
                    cx,
                    *plain,
                    format!("`{text}` is not aggregated, but the query has no `GROUP BY`"),
                )
                .emit();
            }
        }
    }
}
