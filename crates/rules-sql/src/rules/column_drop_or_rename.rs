use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::ALTER_ACTION;

use super::info;

/// Dropping or renaming a column breaks every query that still names it, including those
/// of the version of the application that runs while the migration deploys. Stopping all
/// reads first, then removing the column in a later release, avoids the outage.
pub(crate) struct ColumnDropOrRename(RuleInfo);

impl ColumnDropOrRename {
    pub(crate) fn new() -> Self {
        Self(info(
            "column-drop-or-rename",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a migration drops or renames a column that running code may still use",
        ))
    }
}

impl Default for ColumnDropOrRename {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ColumnDropOrRename {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for action in cx.nodes_of(ALTER_ACTION) {
            let words: Vec<String> = action
                .child_tokens()
                .take(3)
                .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
                .collect();
            let drop =
                words.first().is_some_and(|w| w == "drop") && words.get(1).is_some_and(|w| w == "column");
            let rename =
                words.first().is_some_and(|w| w == "rename") && words.get(1).is_some_and(|w| w == "column");
            if drop || rename {
                let what = if drop { "dropping" } else { "renaming" };
                super::report(cx, action, format!("{what} a column breaks code that still uses it")).emit();
            }
        }
    }
}
