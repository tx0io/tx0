use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::LABELED_STMT;

use super::info;

/// Labels let `break` and `continue` leave several loops at once, which makes the flow of a
/// function harder to follow. A function that returns, or a flag, usually reads better.
///
/// Reported are all labeled statements.
pub(crate) struct LabeledStatement(RuleInfo);

impl LabeledStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "labeled-statement",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a statement is labeled for `break` or `continue` to jump to",
        ))
    }
}

impl Default for LabeledStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabeledStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for label in cx.nodes_of(LABELED_STMT) {
            let name = label.first_child().unwrap_or(label);
            cx.report(name, "this label is a target for jumps out of nested statements").emit();
        }
    }
}
