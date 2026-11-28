use tx0_c::kind::{ELSE_KW, IF_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `if (a) ... else if (b) ...` with no final `else`: a chain of conditions that ends
/// without saying what happens when none holds leaves a reader to guess whether that case
/// was considered. A final `else`, even an empty one with a comment, says it was.
///
/// Chains of at least one `else if` count, at their last `if`.
pub(crate) struct ElseIfWithoutElse(RuleInfo);

impl ElseIfWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-if-without-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a chain of `else if` ends without a final `else`",
        ))
    }
}

impl Default for ElseIfWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseIfWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let else_if = stmt.parent().is_some_and(|p| {
                p.kind() == IF_STMT && p.child_token(ELSE_KW).is_some() && p.children().last() == Some(stmt)
            });
            if !else_if || stmt.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this chain of `else if` has no final `else`",
            )
            .note("a final `else` says what happens when no condition holds")
            .emit();
        }
    }
}
