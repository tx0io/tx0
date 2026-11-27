use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `continue` skips the rest of a loop body from somewhere inside it. To know when the
/// code after it runs, the reader has to find every `continue` above. An `if` around that
/// code, or a method that returns early, states the condition where it applies.
pub(crate) struct ContinueStatement(RuleInfo);

impl ContinueStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "continue-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop is continued early with `continue`, so the rest of its body runs only under conditions stated elsewhere",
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
        let mut found: Vec<_> = cx.nodes_of(tx0_java::kind::CONTINUE_STMT).collect();
        found.sort_by_key(|n| n.id());
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(cx, keyword, "this `continue` skips the rest of the loop body");
        }
    }
}
