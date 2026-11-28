use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{SET_STMT, TABLE_HINT};

use super::info;

/// `WITH (NOLOCK)` and the isolation level `READ UNCOMMITTED` read rows that other
/// transactions have not committed: values that may be rolled back, rows read twice or
/// skipped while pages split. Snapshot isolation avoids blocking without those errors.
pub(crate) struct NolockHint(RuleInfo);

impl NolockHint {
    pub(crate) fn new() -> Self {
        Self(info(
            "nolock-hint",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a query reads uncommitted data through `NOLOCK` or `READ UNCOMMITTED`",
        ))
    }
}

impl Default for NolockHint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NolockHint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for hint in cx.nodes_of(TABLE_HINT) {
            let dirty = hint.tokens().any(|t| {
                t.text().eq_ignore_ascii_case(b"nolock") || t.text().eq_ignore_ascii_case(b"readuncommitted")
            });
            if dirty {
                super::report(
                    cx,
                    hint,
                    "this reads uncommitted rows, which may be rolled back, missed or read twice",
                )
                .emit();
            }
        }
        for set in cx.nodes_of(SET_STMT) {
            let text = cx.text_of(set).to_ascii_lowercase();
            let words: Vec<&str> = text.split_whitespace().collect();
            if words.windows(2).any(|w| w[0] == "read" && w[1].trim_end_matches(';') == "uncommitted") {
                super::report(
                    cx,
                    set,
                    "this reads uncommitted rows, which may be rolled back, missed or read twice",
                )
                .emit();
            }
        }
    }
}
