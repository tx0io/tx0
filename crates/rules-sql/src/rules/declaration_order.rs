use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{BLOCK, CURSOR_DECL, DECLARE_STMT, HANDLER_DECL, STMT_LIST};

use super::info;
use crate::syntax::{dialect, statements};

/// A MySQL block must declare its variables and conditions first, then its cursors, then
/// its handlers, all before any other statement; MySQL rejects any other order.
pub(crate) struct DeclarationOrder(RuleInfo);

impl DeclarationOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "declaration-order",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a MySQL `DECLARE` comes after a statement, or out of the order variables, cursors, handlers",
        ))
    }
}

impl Default for DeclarationOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeclarationOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::MySql {
            return;
        }
        for block in cx.nodes_of(BLOCK) {
            let Some(list) = block.child(STMT_LIST) else { continue };
            let mut stage = 0;
            for statement in statements(list) {
                let rank = if statement.kind() != DECLARE_STMT {
                    3
                } else if statement.child(HANDLER_DECL).is_some() {
                    2
                } else {
                    i32::from(statement.child(CURSOR_DECL).is_some())
                };
                if statement.kind() == DECLARE_STMT && rank < stage {
                    super::report(
                        cx,
                        statement,
                        "declarations come first, in the order variables, cursors, handlers",
                    )
                    .emit();
                    break;
                }
                stage = stage.max(rank);
            }
        }
    }
}
