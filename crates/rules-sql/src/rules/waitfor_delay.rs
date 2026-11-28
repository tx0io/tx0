use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::GENERIC_STMT;

use super::info;

/// `WAITFOR DELAY` and `pg_sleep` stop the session while holding its locks and its
/// connection, which ties up resources that other sessions wait for.
pub(crate) struct WaitforDelay(RuleInfo);

impl WaitforDelay {
    pub(crate) fn new() -> Self {
        Self(info(
            "waitfor-delay",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a statement waits for a fixed time with `WAITFOR DELAY` or `pg_sleep`",
        ))
    }
}

impl Default for WaitforDelay {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WaitforDelay {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(GENERIC_STMT) {
            let mut tokens = statement.child_tokens();
            let (Some(first), Some(second)) = (tokens.next(), tokens.next()) else { continue };
            if first.text().eq_ignore_ascii_case(b"waitfor") && second.text().eq_ignore_ascii_case(b"delay") {
                super::report(cx, statement, "this waits while holding the session's locks and connection")
                    .emit();
            }
        }
        for call in cx.nodes_of(tx0_sql::kind::CALL_EXPR) {
            if crate::syntax::call_name(call).is_some_and(|n| n == "pg_sleep" || n == "sleep")
                && crate::syntax::in_procedural_code(call)
            {
                super::report(cx, call, "this waits while holding the session's locks and connection").emit();
            }
        }
    }
}
