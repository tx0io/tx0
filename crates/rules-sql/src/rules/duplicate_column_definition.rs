use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_DEF, TABLE_ELEMENTS};

use super::info;
use crate::syntax::normalize;

/// The same column defined twice in one `CREATE TABLE`, which the database rejects, so the
/// table is never created. Names are compared without case and quotes.
pub(crate) struct DuplicateColumnDefinition(RuleInfo);

impl DuplicateColumnDefinition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-column-definition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a table defines the same column twice",
        ))
    }
}

impl Default for DuplicateColumnDefinition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateColumnDefinition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for elements in cx.nodes_of(TABLE_ELEMENTS) {
            if crate::syntax::has_error(elements) {
                continue;
            }
            let mut seen: Vec<String> = Vec::new();
            for column in elements.children().filter(|c| c.kind() == COLUMN_DEF) {
                let Some(name) = column.first_token().map(|t| normalize(t.text())) else { continue };
                // ClickHouse projections and indexes look like columns to the grammar.
                if matches!(name.as_str(), "projection" | "index" | "key") {
                    continue;
                }
                if seen.contains(&name) {
                    super::report(cx, column, format!("the column `{name}` is already defined")).emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}
