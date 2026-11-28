use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CREATE_PROCEDURE_STMT, ROUTINE_BODY, SET_STMT};

use super::info;
use crate::syntax::{dialect, routine_name};

/// A SQL Server procedure without `SET NOCOUNT ON` sends a "rows affected" message to the
/// client after every statement. The messages cost round trips, and some client libraries
/// take the first one for the procedure's result.
pub(crate) struct MissingNocount(RuleInfo);

impl MissingNocount {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-nocount",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a T-SQL procedure does not turn on `NOCOUNT`",
        ))
    }
}

impl Default for MissingNocount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingNocount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for procedure in cx.nodes_of(CREATE_PROCEDURE_STMT) {
            let Some(body) = procedure.child(ROUTINE_BODY) else { continue };
            let sets = body.descendants().filter(|d| d.kind() == SET_STMT).any(|s| {
                let text = cx.text_of(s).to_ascii_lowercase();
                text.contains("nocount")
                    && text.split_whitespace().last().is_some_and(|w| w.trim_end_matches(';') == "on")
            });
            if !sets {
                let Some((name, at)) = routine_name(procedure) else { continue };
                super::report(cx, at, format!("`{name}` does not `SET NOCOUNT ON`")).emit();
            }
        }
    }
}
