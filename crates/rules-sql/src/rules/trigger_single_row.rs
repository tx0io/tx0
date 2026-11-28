use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    ALIAS, CREATE_TRIGGER_STMT, FROM_CLAUSE, QUERY_SPEC, SELECT_ITEM, SELECT_LIST, VARIABLE,
};

use super::info;
use crate::scope::tables;
use crate::syntax::dialect;

/// A SQL Server trigger fires once per statement, with all changed rows in `inserted` and
/// `deleted`. `SELECT @id = id FROM inserted` keeps the value of one arbitrary row, so a
/// statement that changes several rows is handled as if it changed one.
pub(crate) struct TriggerSingleRow(RuleInfo);

impl TriggerSingleRow {
    pub(crate) fn new() -> Self {
        Self(info(
            "trigger-single-row",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a T-SQL trigger reads `inserted` or `deleted` into a variable, as if one row changed",
        ))
    }
}

impl Default for TriggerSingleRow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TriggerSingleRow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            if spec.ancestors().all(|a| a.kind() != CREATE_TRIGGER_STMT) {
                continue;
            }
            let Some(from) = spec.child(FROM_CLAUSE) else { continue };
            let pseudo = tables(from)
                .iter()
                .any(|t| t.name.as_deref().is_some_and(|n| n == "inserted" || n == "deleted"));
            if !pseudo {
                continue;
            }
            let assigns = spec.child(SELECT_LIST).is_some_and(|list| {
                list.children().filter(|i| i.kind() == SELECT_ITEM).any(|item| {
                    item.child(ALIAS)
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .is_some_and(|t| t.kind() == VARIABLE)
                })
            });
            if assigns {
                super::report(
                    cx,
                    spec,
                    "a statement may change many rows; this keeps the value of one of them",
                )
                .emit();
            }
        }
    }
}
