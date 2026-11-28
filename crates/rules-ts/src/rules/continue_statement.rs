use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CONTINUE_STMT;

use super::info;

/// `continue` jumps to the next iteration from the middle of the body, so the code after it
/// runs only on some iterations without that being visible from its indentation. An `if`
/// around that code shows it.
///
/// Reported are all `continue` statements.
pub(crate) struct ContinueStatement(RuleInfo);

impl ContinueStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "continue-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop skips the rest of an iteration with `continue`",
        ))
    }
}

impl Default for ContinueStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContinueStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(CONTINUE_STMT) {
            cx.report(stmt, "`continue` skips the rest of this iteration").emit();
        }
    }
}
