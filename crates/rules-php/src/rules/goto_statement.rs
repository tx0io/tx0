use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::GOTO_STMT;
use tx0_rule::{Context, Rule};

use super::info;

/// `goto` jumps to a label anywhere in the function, which makes the flow hard to follow;
/// loops, `break`, `continue` and early returns say the same in a structured way.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info("goto-statement", Tier::Strict, Level::Warning, &["smell"], "a `goto` jumps to a label"))
    }
}

impl Rule for GotoStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(GOTO_STMT).collect();
        for node in found {
            cx.report(node, "`goto` jumps to a label").note("use a loop, `break` or an early return").emit();
        }
    }
}
