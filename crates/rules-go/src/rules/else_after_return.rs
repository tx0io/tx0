use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, ELSE_KW, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{If, statements};

/// `if err != nil { return err } else { use(v) }`: the first branch never falls through,
/// so the `else` only indents the normal path. Go code keeps the normal path at the left
/// margin and handles the exceptions in early returns.
///
/// The branch must end in a `return`, and the `if` must have no init statement, whose
/// variables the `else` could be using, and must not itself be the `else` of another `if`.
/// Chains with `else if` are left alone.
pub(crate) struct ElseAfterReturn(RuleInfo);

impl ElseAfterReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `else` follows a branch that always returns, so its body could follow the `if` unindented",
        ))
    }
}

impl Default for ElseAfterReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            let Some(parts) = If::of(stmt) else { continue };
            if parts.otherwise.is_none_or(|o| o.kind() != BLOCK) {
                continue;
            }
            if parts.init.is_some() || statements(parts.then).last().is_none_or(|s| s.kind() != RETURN_STMT) {
                continue;
            }
            let Some(keyword) = stmt.child_token(ELSE_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "the `if` branch returns, so this `else` only indents the code in it",
            )
            .note("drop the `else` and put its statements after the `if`")
            .emit();
        }
    }
}
