use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::OBJECT_NAME;

use super::info;
use crate::syntax::dialect;

/// A T-SQL global temporary table, `##name`, is shared by every session: two runs of the
/// same code at once read and change each other's rows, and the table disappears when the
/// session that made it ends. A local `#name` belongs to one session.
pub(crate) struct GlobalTempTable(RuleInfo);

impl GlobalTempTable {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-temp-table",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a global temporary table shared by all sessions is used",
        ))
    }
}

impl Default for GlobalTempTable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalTempTable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        let mut seen: Vec<String> = Vec::new();
        for name in cx.nodes_of(OBJECT_NAME) {
            let Some(first) = name.first_token() else { continue };
            if !first.text().starts_with(b"##") {
                continue;
            }
            let key = String::from_utf8_lossy(first.text()).to_lowercase();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            super::report(cx, name, format!("`{key}` is shared by every session; use a local `#` table"))
                .emit();
        }
    }
}
