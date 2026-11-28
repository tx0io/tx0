use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::GOTO_STMT;

use super::info;

/// `GOTO` jumps make the order in which statements run hard to follow; loops, `EXIT` and
/// separate routines say the same in a structured way.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-statement",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a `GOTO` statement jumps to a label",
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
        for node in cx.nodes_of(GOTO_STMT) {
            super::report(cx, node, "`GOTO` makes the flow hard to follow").emit();
        }
    }
}
