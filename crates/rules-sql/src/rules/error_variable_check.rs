use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::VARIABLE_REF;

use super::info;

/// Checking `@@ERROR` after each statement handles errors only where the check is written,
/// and the value is reset by the next statement, including the `IF` that tests it.
/// `TRY ... CATCH` handles every error of a block.
pub(crate) struct ErrorVariableCheck(RuleInfo);

impl ErrorVariableCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-variable-check",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "errors are handled by testing `@@ERROR` instead of `TRY ... CATCH`",
        ))
    }
}

impl Default for ErrorVariableCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorVariableCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for reference in cx.nodes_of(VARIABLE_REF) {
            if reference.text().eq_ignore_ascii_case(b"@@error") {
                super::report(
                    cx,
                    reference,
                    "`@@ERROR` covers only the previous statement; use `TRY ... CATCH`",
                )
                .emit();
            }
        }
    }
}
