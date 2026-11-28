use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CREATE_VIEW_STMT, SELECT_ITEM, SELECT_LIST, SELECT_STMT, STAR_EXPR};

use super::info;
use crate::syntax::query_specs;

/// `CREATE VIEW v AS SELECT * FROM t`: the databases expand the `*` when the view is
/// created, so columns added to `t` later are missing from the view, and in SQL Server the
/// view can return columns shifted against their names after a change to `t`.
pub(crate) struct ViewSelectStar(RuleInfo);

impl ViewSelectStar {
    pub(crate) fn new() -> Self {
        Self(info(
            "view-select-star",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a view selects `*`, whose columns are fixed when the view is created",
        ))
    }
}

impl Default for ViewSelectStar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ViewSelectStar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for view in cx.nodes_of(CREATE_VIEW_STMT) {
            let Some(query) = view.child(SELECT_STMT) else { continue };
            for spec in query_specs(query) {
                let Some(list) = spec.child(SELECT_LIST) else { continue };
                if let Some(star) = list
                    .children()
                    .filter(|i| i.kind() == SELECT_ITEM)
                    .filter_map(tx0_syntax::SyntaxNode::first_child)
                    .find(|e| e.kind() == STAR_EXPR)
                {
                    super::report(cx, star, "the view's columns are fixed when it is created; list them")
                        .emit();
                }
            }
        }
    }
}
