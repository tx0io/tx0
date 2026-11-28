use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{INSERT_STMT, SELECT_ITEM, SELECT_LIST, SELECT_STMT, STAR_EXPR};

use super::info;
use crate::syntax::query_specs;

/// `INSERT INTO t SELECT * FROM s` copies columns by position: when either table gains or
/// reorders a column, values land in the wrong columns or the statement fails.
pub(crate) struct InsertSelectStar(RuleInfo);

impl InsertSelectStar {
    pub(crate) fn new() -> Self {
        Self(info(
            "insert-select-star",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an `INSERT` copies rows with `SELECT *`, matching columns by position",
        ))
    }
}

impl Default for InsertSelectStar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsertSelectStar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for insert in cx.nodes_of(INSERT_STMT) {
            let Some(query) = insert.child(SELECT_STMT) else { continue };
            for spec in query_specs(query) {
                let star = spec.child(SELECT_LIST).and_then(|l| {
                    l.children()
                        .filter(|i| i.kind() == SELECT_ITEM)
                        .filter_map(tx0_syntax::SyntaxNode::first_child)
                        .find(|e| e.kind() == STAR_EXPR)
                });
                if let Some(star) = star {
                    super::report(cx, star, "`*` copies columns by position; list them").emit();
                }
            }
        }
    }
}
