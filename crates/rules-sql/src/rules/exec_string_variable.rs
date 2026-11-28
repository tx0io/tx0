use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{EXEC_STMT, PAREN_EXPR};

use super::info;
use crate::syntax::dialect;

/// `EXEC (@sql)` runs a string with no way to pass values separately, so every value has
/// to be pasted into it. `sp_executesql` takes parameters, which keeps values out of the
/// statement text and lets SQL Server reuse the plan.
pub(crate) struct ExecStringVariable(RuleInfo);

impl ExecStringVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "exec-string-variable",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-89"],
            "`EXEC` runs a string built in a variable instead of `sp_executesql` with parameters",
        ))
    }
}

impl Default for ExecStringVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExecStringVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for exec in cx.nodes_of(EXEC_STMT) {
            let Some(paren) = exec.first_child().filter(|c| c.kind() == PAREN_EXPR) else { continue };
            if paren.descendants().any(|d| d.kind() == tx0_sql::kind::VARIABLE_REF) {
                super::report(
                    cx,
                    exec,
                    "`EXEC` of a built string cannot take parameters; use `sp_executesql`",
                )
                .emit();
            }
        }
    }
}
