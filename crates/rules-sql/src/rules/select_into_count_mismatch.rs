use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    INTO_CLAUSE, NAME_REF, OBJECT_NAME, QUERY_SPEC, SELECT_ITEM, SELECT_LIST, STAR_EXPR, VARIABLE_REF,
};

use super::info;
use crate::syntax::in_procedural_code;

/// `SELECT a, b INTO x FROM t` in procedural code: the number of selected values differs
/// from the number of variables they go into, which Oracle and MySQL reject.
pub(crate) struct SelectIntoCountMismatch(RuleInfo);

impl SelectIntoCountMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "select-into-count-mismatch",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `SELECT ... INTO` selects a different number of values than it has variables",
        ))
    }
}

impl Default for SelectIntoCountMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelectIntoCountMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(QUERY_SPEC) {
            let (Some(into), Some(list)) = (spec.child(INTO_CLAUSE), spec.child(SELECT_LIST)) else {
                continue;
            };
            if !in_procedural_code(spec) || into.children().any(|c| c.kind() == OBJECT_NAME) {
                continue;
            }
            let targets =
                into.children().filter(|c| c.kind() == NAME_REF || c.kind() == VARIABLE_REF).count();
            let items: Vec<_> = list.children().filter(|i| i.kind() == SELECT_ITEM).collect();
            if targets <= 1 || items.iter().any(|i| i.first_child().is_some_and(|e| e.kind() == STAR_EXPR)) {
                continue;
            }
            if items.len() != targets {
                super::report(cx, into, format!("{} values go into {targets} variables", items.len())).emit();
            }
        }
    }
}
