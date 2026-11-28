use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{FROM_CLAUSE, IS_EXPR, NAME_REF, NOT_KW, NULL_KW, QUERY_SPEC, WHERE_CLAUSE};

use super::info;
use crate::scope::{Catalog, tables};
use crate::syntax::parts;

/// `WHERE c IS NULL` on a column the file creates as `NOT NULL` is never true, outside of
/// outer joins: the test was meant for another column.
pub(crate) struct NullTestOnNotNullColumn(RuleInfo);

impl NullTestOnNotNullColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-test-on-not-null-column",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`IS NULL` tests a column that the file declares `NOT NULL`, so the test is never true",
        ))
    }
}

impl Default for NullTestOnNotNullColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullTestOnNotNullColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let catalog = cx.shared(Catalog::new);
        if catalog.tables.is_empty() {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            let (Some(from), Some(clause)) = (spec.child(FROM_CLAUSE), spec.child(WHERE_CLAUSE)) else {
                continue;
            };
            if from.descendants().any(|n| n.kind() == tx0_sql::kind::JOIN_EXPR) {
                continue;
            }
            let found = tables(from);
            let [table] = found.as_slice() else { continue };
            let Some(definition) = table.name.as_deref().and_then(|n| catalog.table(n)) else { continue };
            for test in clause.descendants().filter(|n| n.kind() == IS_EXPR) {
                if test.child_token(NOT_KW).is_some() || test.child_token(NULL_KW).is_none() {
                    continue;
                }
                let Some(column) = test.first_child().filter(|c| c.kind() == NAME_REF) else { continue };
                let Some(name) = parts(column).pop() else { continue };
                if definition.column(&name).is_some_and(|c| c.not_null) {
                    super::report(
                        cx,
                        test,
                        format!("`{name}` is declared `NOT NULL`, so this is never true"),
                    )
                    .emit();
                }
            }
        }
    }
}
