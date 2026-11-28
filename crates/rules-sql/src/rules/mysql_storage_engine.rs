use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::TABLE_OPTION;

use super::info;
use crate::syntax::dialect;

/// MySQL's `MyISAM` engine has no transactions, no foreign keys and no crash recovery, so a
/// failed statement or a crash leaves partial changes. `InnoDB` is the default for good
/// reasons.
pub(crate) struct MysqlStorageEngine(RuleInfo);

impl MysqlStorageEngine {
    pub(crate) fn new() -> Self {
        Self(info(
            "mysql-storage-engine",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a MySQL table uses the `MyISAM` engine, which has no transactions",
        ))
    }
}

impl Default for MysqlStorageEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MysqlStorageEngine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::MySql {
            return;
        }
        for option in cx.nodes_of(TABLE_OPTION) {
            let text = cx.text_of(option).to_ascii_lowercase();
            if text.contains("engine") && text.contains("myisam") {
                super::report(cx, option, "MyISAM has no transactions or crash recovery; use InnoDB").emit();
            }
        }
    }
}
