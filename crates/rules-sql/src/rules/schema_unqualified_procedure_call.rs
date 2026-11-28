use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{EXEC_STMT, OBJECT_NAME};

use super::info;
use crate::syntax::{dialect, parts};

/// `EXEC usp_DoWork` without a schema makes SQL Server look the procedure up in the
/// caller's default schema first, which costs a lookup on every call and can find a
/// different procedure for a user with another default schema.
pub(crate) struct SchemaUnqualifiedProcedureCall(RuleInfo);

impl SchemaUnqualifiedProcedureCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "schema-unqualified-procedure-call",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a T-SQL procedure is called without its schema",
        ))
    }
}

impl Default for SchemaUnqualifiedProcedureCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SchemaUnqualifiedProcedureCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for exec in cx.nodes_of(EXEC_STMT) {
            let Some(name) = exec.child(OBJECT_NAME) else { continue };
            let names = parts(name);
            if names.len() == 1
                && !names[0].starts_with("sp_")
                && !names[0].starts_with("xp_")
                && !names[0].starts_with('@')
            {
                super::report(cx, name, "call the procedure with its schema, such as `dbo.`").emit();
            }
        }
    }
}
