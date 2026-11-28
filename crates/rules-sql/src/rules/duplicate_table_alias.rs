use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::FROM_CLAUSE;

use super::info;
use crate::scope::tables;

/// `FROM orders o JOIN owners o`: two tables of one `FROM` go by the same name, so a
/// reference such as `o.id` is ambiguous, which the database rejects.
pub(crate) struct DuplicateTableAlias(RuleInfo);

impl DuplicateTableAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-table-alias",
            Tier::Default,
            Level::Error,
            &["bug"],
            "two tables of one `FROM` clause have the same alias or name",
        ))
    }
}

impl Default for DuplicateTableAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateTableAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for from in cx.nodes_of(FROM_CLAUSE) {
            let found = tables(from);
            for (i, table) in found.iter().enumerate() {
                let Some(name) = table.reference() else { continue };
                if found[..i].iter().any(|t| t.reference() == Some(name)) {
                    super::report(
                        cx,
                        table.node,
                        format!("`{name}` already names another table of this `FROM`"),
                    )
                    .emit();
                }
            }
        }
    }
}
