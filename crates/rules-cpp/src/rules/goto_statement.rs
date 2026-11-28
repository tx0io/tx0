use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::GOTO_STMT;
use tx0_rule::{Context, Rule};

use super::info;

/// `goto` makes control flow harder to follow and, in C++, can skip over initializations,
/// which the compiler rejects for some jumps but not all. Loops, early returns and RAII
/// objects that clean up in their destructors cover its usual purposes.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-statement",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a function jumps with `goto`",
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
            cx.report(stmt, "this jumps with `goto`")
                .note("use a loop, an early return or an object whose destructor cleans up")
                .emit();
        }
    }
}
