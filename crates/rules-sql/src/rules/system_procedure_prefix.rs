use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::CREATE_PROCEDURE_STMT;

use super::info;
use crate::syntax::{dialect, routine_name};

/// SQL Server looks for procedures named `sp_...` in the `master` database first, which
/// costs a lookup on every call, and a system procedure of the same name added in a later
/// version takes precedence over the user's.
pub(crate) struct SystemProcedurePrefix(RuleInfo);

impl SystemProcedurePrefix {
    pub(crate) fn new() -> Self {
        Self(info(
            "system-procedure-prefix",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a T-SQL procedure is named with the `sp_` prefix of system procedures",
        ))
    }
}

impl Default for SystemProcedurePrefix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SystemProcedurePrefix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for procedure in cx.nodes_of(CREATE_PROCEDURE_STMT) {
            let Some((name, at)) = routine_name(procedure) else { continue };
            let bare = name.trim_matches(|c| c == '[' || c == ']' || c == '"');
            if bare.len() > 3 && bare[..3].eq_ignore_ascii_case("sp_") {
                super::report(cx, at, format!("`{bare}` is looked up among the system procedures first"))
                    .emit();
            }
        }
    }
}
