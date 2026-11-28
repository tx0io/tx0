use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXISTS_EXPR, SELECT_ITEM, STAR_EXPR};

use super::info;

/// `SELECT *` reads every column, also the ones nobody uses, which costs I/O and network
/// and defeats covering indexes, and the result changes shape when the table does. Inside
/// `EXISTS` the select list does not matter and is left alone.
pub(crate) struct SelectStar(RuleInfo);

impl SelectStar {
    pub(crate) fn new() -> Self {
        Self(info(
            "select-star",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a query selects `*` instead of the columns it needs",
        ))
    }
}

impl Default for SelectStar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelectStar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for item in cx.nodes_of(SELECT_ITEM) {
            let Some(star) = item.first_child().filter(|e| e.kind() == STAR_EXPR) else { continue };
            if item.ancestors().any(|a| a.kind() == EXISTS_EXPR) {
                continue;
            }
            super::report(cx, star, "`*` selects every column; list the ones needed").emit();
        }
    }
}
