use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    ALIAS, CREATE_TRIGGER_STMT, EXISTS_EXPR, INSERT_STMT, INTO_CLAUSE, QUERY_SPEC, SELECT_ITEM, SELECT_LIST,
    SELECT_STMT, STMT_LIST, VARIABLE,
};

use super::info;
use crate::syntax::dialect;

/// A `SELECT` in a SQL Server trigger that returns rows sends them to whatever client ran
/// the statement that fired the trigger, which does not expect them. Returning results
/// from triggers is deprecated and can be turned off server-wide.
pub(crate) struct TriggerReturnsResults(RuleInfo);

impl TriggerReturnsResults {
    pub(crate) fn new() -> Self {
        Self(info(
            "trigger-returns-results",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a T-SQL trigger returns rows to the client of the statement that fired it",
        ))
    }
}

impl Default for TriggerReturnsResults {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TriggerReturnsResults {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for statement in cx.nodes_of(SELECT_STMT) {
            if statement.parent().is_none_or(|p| p.kind() != STMT_LIST)
                || statement.ancestors().all(|a| a.kind() != CREATE_TRIGGER_STMT)
            {
                continue;
            }
            if statement.ancestors().any(|a| a.kind() == INSERT_STMT || a.kind() == EXISTS_EXPR) {
                continue;
            }
            let Some(spec) = statement.child(QUERY_SPEC) else { continue };
            if spec.child(INTO_CLAUSE).is_some() {
                continue;
            }
            let assigns = spec.child(SELECT_LIST).is_some_and(|l| {
                l.children().filter(|i| i.kind() == SELECT_ITEM).any(|i| {
                    i.child(ALIAS)
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .is_some_and(|t| t.kind() == VARIABLE)
                })
            });
            if !assigns {
                super::report(cx, statement, "this returns rows from a trigger to an unsuspecting client")
                    .emit();
            }
        }
    }
}
