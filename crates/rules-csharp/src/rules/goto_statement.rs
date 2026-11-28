use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CASE_KW, DEFAULT_KW, GOTO_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A `goto` to a label makes the order of execution something to trace by hand. Loops with
/// `break` and `continue`, or a helper method with `return`, express the same flow. `goto
/// case` and `goto default` in a `switch` are left alone.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-statement",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`goto` jumps to a label",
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
        for stmt in cx.nodes_of(GOTO_STMT) {
            if stmt.child_tokens().any(|t| t.kind() == CASE_KW || t.kind() == DEFAULT_KW) {
                continue;
            }
            cx.report(stmt, "`goto` jumps to a label").emit();
        }
    }
}
