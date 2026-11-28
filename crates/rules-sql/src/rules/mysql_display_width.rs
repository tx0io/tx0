use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{DATA_TYPE, L_PAREN};

use super::info;
use crate::syntax::{dialect, normalize};

/// `INT(11)` in MySQL does not limit the values; the number is a display width, which
/// MySQL 8 has deprecated along with `ZEROFILL`. Readers often take it for a size limit.
pub(crate) struct MysqlDisplayWidth(RuleInfo);

impl MysqlDisplayWidth {
    pub(crate) fn new() -> Self {
        Self(info(
            "mysql-display-width",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a MySQL integer type has a display width, which is deprecated and limits nothing",
        ))
    }
}

impl Default for MysqlDisplayWidth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MysqlDisplayWidth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::MySql {
            return;
        }
        for data_type in cx.nodes_of(DATA_TYPE) {
            let Some(name) = data_type.first_token().map(|t| normalize(t.text())) else { continue };
            if !matches!(name.as_str(), "int" | "integer" | "bigint" | "smallint" | "mediumint" | "tinyint") {
                continue;
            }
            let width = data_type.child_token(L_PAREN).is_some();
            // `tinyint(1)` is the conventional spelling of a boolean.
            if width && !(name == "tinyint" && cx.text_of(data_type).contains("(1)")) {
                super::report(cx, data_type, "the number in parentheses is a display width, not a limit")
                    .emit();
            }
        }
    }
}
