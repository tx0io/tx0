use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::GOTO_STMT;
use tx0_rule::{Context, Rule};

use super::info;

/// `goto retry`: a jump to a label makes the reader find the label and work out the state
/// at both ends, where a loop, `break` or `continue`, or a function says the same with a
/// structure. Generated code and a few low-level packages use it on purpose.
///
/// Reported is every `goto` statement.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "control jumps to a label with `goto`",
        ))
    }
}

impl Default for GotoStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GotoStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("goto ") {
            return;
        }
        for stmt in cx.nodes_of(GOTO_STMT) {
            cx.report(stmt, "`goto` jumps to a label")
                .note("use a loop, `break`, `continue` or a function")
                .emit();
        }
    }
}
