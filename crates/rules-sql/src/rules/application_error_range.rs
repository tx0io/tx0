use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::{call_args, call_name, integer};

/// `RAISE_APPLICATION_ERROR(-1, ...)`: Oracle reserves the numbers -20000 to -20999 for
/// application errors and rejects any other number at run time, so the intended error is
/// replaced by an error about the call.
pub(crate) struct ApplicationErrorRange(RuleInfo);

impl ApplicationErrorRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "application-error-range",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`RAISE_APPLICATION_ERROR` is given an error number outside -20999 to -20000",
        ))
    }
}

impl Default for ApplicationErrorRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ApplicationErrorRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).as_deref() != Some("raise_application_error") {
                continue;
            }
            let Some(first) = call_args(call).into_iter().next() else { continue };
            let Some(number) = integer(first) else { continue };
            if !(-20999..=-20000).contains(&number) {
                super::report(
                    cx,
                    first,
                    format!("{number} is outside the range -20999 to -20000 of application errors"),
                )
                .emit();
            }
        }
    }
}
