use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COMMIT_STMT, CREATE_FUNCTION_STMT, FUNCTION_KW, PRAGMA_DECL, ROLLBACK_STMT, SUBPROGRAM};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::ROUTINES;

/// A function that commits or rolls back: MySQL rejects it, PostgreSQL fails when it runs,
/// and Oracle fails when the function is called from a query, unless it is an autonomous
/// transaction. Functions compute values; procedures control transactions.
pub(crate) struct TransactionControlInFunction(RuleInfo);

impl TransactionControlInFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "transaction-control-in-function",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a function commits or rolls back a transaction",
        ))
    }
}

impl Default for TransactionControlInFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransactionControlInFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let nodes: Vec<SyntaxNode<'_>> = cx.nodes_of(COMMIT_STMT).chain(cx.nodes_of(ROLLBACK_STMT)).collect();
        for node in nodes {
            let Some(routine) = node.ancestors().find(|a| ROUTINES.contains(&a.kind())) else { continue };
            let function = routine.kind() == CREATE_FUNCTION_STMT
                || routine.kind() == SUBPROGRAM && routine.child_token(FUNCTION_KW).is_some();
            let autonomous = routine.descendants().any(|d| {
                d.kind() == PRAGMA_DECL && cx.text_of(d).to_ascii_lowercase().contains("autonomous")
            });
            if function && !autonomous && !cx.text_of(node).to_ascii_lowercase().contains("to savepoint") {
                super::report(cx, node, "a function cannot end the caller's transaction").emit();
            }
        }
    }
}
