use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{COMMIT_STMT, CREATE_TRIGGER_STMT, PRAGMA_DECL, ROLLBACK_STMT};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::dialect;

/// A `COMMIT` or `ROLLBACK` in an Oracle or MySQL trigger fails when the trigger fires:
/// the trigger runs inside the transaction of the statement that fired it, which it must
/// not end. Oracle allows it only in an autonomous transaction.
pub(crate) struct CommitInTrigger(RuleInfo);

impl CommitInTrigger {
    pub(crate) fn new() -> Self {
        Self(info(
            "commit-in-trigger",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a trigger commits or rolls back the transaction of the statement that fired it",
        ))
    }
}

impl Default for CommitInTrigger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommitInTrigger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !matches!(dialect(cx.tree().root()), Dialect::PlSql | Dialect::MySql) {
            return;
        }
        let nodes: Vec<SyntaxNode<'_>> = cx.nodes_of(COMMIT_STMT).chain(cx.nodes_of(ROLLBACK_STMT)).collect();
        for node in nodes {
            let Some(trigger) = node.ancestors().find(|a| a.kind() == CREATE_TRIGGER_STMT) else { continue };
            let autonomous = trigger
                .descendants()
                .filter(|d| d.kind() == PRAGMA_DECL)
                .any(|p| p.text().to_ascii_lowercase().windows(10).any(|w| w == b"autonomous"));
            if autonomous {
                continue;
            }
            super::report(cx, node, "a trigger cannot end the transaction of the statement that fired it")
                .emit();
        }
    }
}
