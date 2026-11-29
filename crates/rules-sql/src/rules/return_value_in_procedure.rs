use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CREATE_PROCEDURE_STMT, PROCEDURE_KW, RETURN_STMT, SUBPROGRAM};

use super::info;
use crate::syntax::{ROUTINES, dialect};

/// `RETURN x` in an Oracle or MySQL procedure: procedures return no value, and the
/// databases reject it. An `OUT` parameter, or a function, returns a value.
pub(crate) struct ReturnValueInProcedure(RuleInfo);

impl ReturnValueInProcedure {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-value-in-procedure",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a PL/SQL or MySQL procedure returns a value",
        ))
    }
}

impl Default for ReturnValueInProcedure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnValueInProcedure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !matches!(dialect(cx.tree().root()), Dialect::PlSql | Dialect::MySql) {
            return;
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            if ret.first_child().is_none() {
                continue;
            }
            let Some(routine) = ret.ancestors().find(|a| ROUTINES.contains(&a.kind())) else { continue };
            let procedure = routine.kind() == CREATE_PROCEDURE_STMT
                || routine.kind() == SUBPROGRAM && routine.child_token(PROCEDURE_KW).is_some();
            if procedure {
                super::report(
                    cx,
                    ret,
                    "a procedure cannot return a value; use an `OUT` parameter or a function",
                )
                .emit();
            }
        }
    }
}
