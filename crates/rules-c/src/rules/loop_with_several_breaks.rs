use tx0_c::kind::{BREAK_STMT, DO_STMT, FOR_STMT, SWITCH_STMT, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// A loop with several `break`s has several exits besides its condition, and what holds
/// after the loop depends on which one was taken.
pub(crate) struct LoopWithSeveralBreaks(RuleInfo);

impl LoopWithSeveralBreaks {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-with-several-breaks",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a loop is left by more than one `break`",
        ))
    }
}

impl Default for LoopWithSeveralBreaks {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopWithSeveralBreaks {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut by_loop: Vec<(SyntaxNode<'_>, Vec<SyntaxNode<'_>>)> = Vec::new();
        for stmt in cx.nodes_of(BREAK_STMT) {
            let Some(target) =
                stmt.ancestors().find(|a| [FOR_STMT, WHILE_STMT, DO_STMT, SWITCH_STMT].contains(&a.kind()))
            else {
                continue;
            };
            if target.kind() == SWITCH_STMT {
                continue;
            }
            match by_loop.iter_mut().find(|(l, _)| *l == target) {
                Some((_, breaks)) => breaks.push(stmt),
                None => by_loop.push((target, vec![stmt])),
            }
        }
        for (_, breaks) in by_loop {
            if breaks.len() < 2 {
                continue;
            }
            let count = breaks.len();
            cx.report(breaks[1], format!("this loop is left by {count} `break` statements")).emit();
        }
    }
}
