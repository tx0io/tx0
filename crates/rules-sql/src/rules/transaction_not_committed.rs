use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BEGIN_TRANSACTION_STMT, COMMIT_STMT, ROLLBACK_STMT};

use super::info;
use crate::flow::{own_nodes, routine_of};

/// A routine that starts a transaction and neither commits nor rolls it back leaves it open
/// for its caller, holding locks until someone ends it. SQL Server reports a mismatched
/// transaction count when the procedure returns.
pub(crate) struct TransactionNotCommitted(RuleInfo);

impl TransactionNotCommitted {
    pub(crate) fn new() -> Self {
        Self(info(
            "transaction-not-committed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a routine begins a transaction and never commits or rolls it back",
        ))
    }
}

impl Default for TransactionNotCommitted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransactionNotCommitted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for begin in cx.nodes_of(BEGIN_TRANSACTION_STMT) {
            let Some(routine) = routine_of(begin) else { continue };
            let ended =
                own_nodes(routine).into_iter().any(|n| n.kind() == COMMIT_STMT || n.kind() == ROLLBACK_STMT);
            if !ended {
                super::report(cx, begin, "this transaction is never committed or rolled back in the routine")
                    .emit();
            }
        }
    }
}
