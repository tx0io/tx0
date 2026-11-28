use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_DEF, DATA_TYPE};

use super::info;
use crate::syntax::normalize;

/// A MySQL `ENUM` column keeps its allowed values in the table definition, so adding a value
/// is a schema change, and the values sort by position rather than by name. A lookup table
/// with a foreign key holds the same values as data.
pub(crate) struct EnumColumn(RuleInfo);

impl EnumColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-column",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a column has an `ENUM` type",
        ))
    }
}

impl Default for EnumColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for data_type in cx.nodes_of(DATA_TYPE) {
            if data_type.parent().is_some_and(|p| p.kind() == COLUMN_DEF)
                && data_type.first_token().is_some_and(|t| normalize(t.text()) == "enum")
            {
                super::report(cx, data_type, "an `ENUM` keeps its values in the schema; use a lookup table")
                    .emit();
            }
        }
    }
}
