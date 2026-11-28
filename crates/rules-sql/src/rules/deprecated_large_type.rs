use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::DATA_TYPE;

use super::info;
use crate::syntax::{dialect, normalize};

/// SQL Server's `text`, `ntext` and `image` are deprecated: most string functions do not
/// take them, and a later version will remove them. `varchar(max)`, `nvarchar(max)` and
/// `varbinary(max)` replace them. Oracle's `LONG` and `LONG RAW` are deprecated in the same
/// way, in favor of `CLOB` and `BLOB`.
pub(crate) struct DeprecatedLargeType(RuleInfo);

impl DeprecatedLargeType {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-large-type",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a deprecated large object type such as `text`, `image` or `LONG` is used",
        ))
    }
}

impl Default for DeprecatedLargeType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedLargeType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let d = dialect(cx.tree().root());
        for data_type in cx.nodes_of(DATA_TYPE) {
            let Some(first) = data_type.first_token() else { continue };
            let name = normalize(first.text());
            let replacement = match (d, name.as_str()) {
                (Dialect::TSql, "text") => "varchar(max)",
                (Dialect::TSql, "ntext") => "nvarchar(max)",
                (Dialect::TSql, "image") => "varbinary(max)",
                (Dialect::PlSql, "long") => "CLOB or BLOB",
                _ => continue,
            };
            super::report(cx, data_type, format!("`{name}` is deprecated; use {replacement}")).emit();
        }
    }
}
