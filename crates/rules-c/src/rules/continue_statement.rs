use tx0_c::kind::CONTINUE_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `continue` jumps over the rest of the body, so a reader has to keep in mind that the
/// statements below it do not always run. Some coding standards ask for the condition to
/// be expressed with `if` and `else` instead.
pub(crate) struct ContinueStatement(RuleInfo);

impl ContinueStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "continue-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop skips to its next pass with `continue`",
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
        let found: Vec<_> = cx.nodes_of(CONTINUE_STMT).collect();
        for stmt in found {
            cx.report(stmt, "this `continue` skips the rest of the loop body").emit();
        }
    }
}
