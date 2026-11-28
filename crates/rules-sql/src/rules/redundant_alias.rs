use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::TABLE_REF;

use super::info;
use crate::scope::table_of;

/// `FROM users users` gives a table an alias equal to its own name, which adds nothing.
pub(crate) struct RedundantAlias(RuleInfo);

impl RedundantAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-alias",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a table is aliased to its own name",
        ))
    }
}

impl Default for RedundantAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(TABLE_REF) {
            let Some(table) = table_of(node) else { continue };
            if table.alias.is_some() && table.alias == table.name {
                let name = table.name.unwrap_or_default();
                super::report(cx, node, format!("the alias repeats the table name `{name}`")).emit();
            }
        }
    }
}
