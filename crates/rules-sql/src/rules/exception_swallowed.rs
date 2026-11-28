use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    CALL_EXPR, CALL_STMT, EXCEPTION_HANDLER, INSERT_STMT, NULL_STMT, RAISE_STMT, RETURN_STMT, ROLLBACK_STMT,
    STMT_LIST, UPDATE_STMT,
};

use super::{handles_others, info};
use crate::syntax::{call_name, statements};

/// A `WHEN OTHERS` handler that neither raises the error again nor records it anywhere:
/// it may print it, but the caller goes on as if the work had succeeded. Raising again,
/// or logging through a procedure or a table, keeps the failure visible.
///
/// Handlers made only of `NULL` are left to the rule for those.
pub(crate) struct ExceptionSwallowed(RuleInfo);

impl ExceptionSwallowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-swallowed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `WHEN OTHERS` handler neither raises the error again nor records it",
        ))
    }
}

impl Default for ExceptionSwallowed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionSwallowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for handler in cx.nodes_of(EXCEPTION_HANDLER) {
            if !handles_others(handler) {
                continue;
            }
            let Some(list) = handler.child(STMT_LIST) else { continue };
            let body: Vec<_> = statements(list).collect();
            if body.is_empty() || body.iter().all(|s| s.kind() == NULL_STMT) {
                continue;
            }
            let handled = list.descendants().any(|n| match n.kind() {
                k if k == RAISE_STMT || k == INSERT_STMT || k == UPDATE_STMT || k == ROLLBACK_STMT => true,
                k if k == RETURN_STMT => n.first_child().is_some(),
                k if k == CALL_STMT => !n
                    .first_child()
                    .and_then(
                        |c| if c.kind() == CALL_EXPR { call_name(c) } else { crate::syntax::last_part(c) },
                    )
                    .is_some_and(|name| {
                        name == "put_line" || name == "put" || name == "new_line" || name == "print"
                    }),
                _ => false,
            });
            if !handled {
                super::report(
                    cx,
                    handler,
                    "this handler hides the error from the caller; raise it again or record it",
                )
                .emit();
            }
        }
    }
}
