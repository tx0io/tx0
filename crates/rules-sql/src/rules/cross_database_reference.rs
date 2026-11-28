use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{OBJECT_NAME, TABLE_REF};

use super::info;
use crate::syntax::{dialect, parts};

/// `OtherDb.dbo.Orders` or `Server.Db.dbo.Orders` ties the code to the names of other
/// databases and servers, which differ between environments, and four-part names run
/// queries across a network link. Synonyms keep the names in one place.
pub(crate) struct CrossDatabaseReference(RuleInfo);

impl CrossDatabaseReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "cross-database-reference",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a table is named with its database or server",
        ))
    }
}

impl Default for CrossDatabaseReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CrossDatabaseReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for table in cx.nodes_of(TABLE_REF) {
            let Some(name) = table.child(OBJECT_NAME) else { continue };
            let names = parts(name);
            if names.len() >= 3 && !matches!(names[0].as_str(), "tempdb" | "master" | "msdb") {
                super::report(
                    cx,
                    name,
                    "a name with its database ties the code to that database's name; use a synonym",
                )
                .emit();
            }
        }
    }
}
