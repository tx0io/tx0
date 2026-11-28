use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// When the `if` branch always leaves, the code in `else` can follow the `if` without being
/// nested in it. Only `if` statements are reported; an `if` used as a value needs its `else`.
pub(crate) struct ElseAfterJump(RuleInfo);

impl ElseAfterJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` branch ends with `return`, `throw`, `break` or `continue` and is still followed by `else`",
        ))
    }
}

impl Default for ElseAfterJump {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let (Some(then), Some(otherwise)) = if_branches(node) else { continue };
            if otherwise.kind() == IF_EXPR || !is_discarded(node) {
                continue;
            }
            let last = if then.kind() == BLOCK { statements(then).last().copied() } else { Some(then) };
            let Some(last) = last else { continue };
            if !matches!(last.kind(), RETURN_EXPR | THROW_EXPR | BREAK_EXPR | CONTINUE_EXPR) {
                continue;
            }
            let Some(keyword) = node.child_token(ELSE_KW) else { continue };
            let at = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(at.start, at.end),
                crate::symbol(node),
                "the `if` branch always leaves, so this `else` is not needed",
            )
            .emit();
        }
    }
}
