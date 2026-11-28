use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{BREAK_STMT, CONTINUE_STMT, LABELED_STMT, NAME_TOKENS, SWITCH_EXPR, SWITCH_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::support::{info_with, limit};
use crate::syntax::{LOOPS, is_body};

/// A loop left or restarted from many places through `break` and `continue` has many paths
/// to follow, and its condition no longer tells when it ends.
///
/// Counted are the `break` and `continue` statements that act on the loop itself: those
/// without a label whose nearest loop or `switch` is this loop (a `break` in a `switch`
/// leaves the `switch`), and those with the loop's label. A loop with more than the
/// parameter `max`, 2 by default, is reported.
pub(crate) struct LoopExits(RuleInfo);

impl LoopExits {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "many-loop-jumps",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a loop has more exits and restarts than the limit allows",
            &[("max", ParamValue::Integer(2), "the most `break` and `continue` statements a loop may have")],
        ))
    }
}

impl Default for LoopExits {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopExits {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut counts: Vec<(SyntaxNode<'_>, usize)> = Vec::new();
        for kind in [BREAK_STMT, CONTINUE_STMT] {
            for jump in cx.nodes_of(kind) {
                if let Some(target) = target(jump) {
                    match counts.iter_mut().find(|(l, _)| *l == target) {
                        Some((_, n)) => *n += 1,
                        None => counts.push((target, 1)),
                    }
                }
            }
        }
        counts.retain(|(_, n)| *n > max);
        counts.sort_by_key(|(l, _)| l.id());
        for (lp, count) in counts {
            let Some(keyword) = lp.first_token() else { continue };
            let range = keyword.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(
                span,
                crate::symbol(lp),
                format!("this loop has {count} `break` and `continue` statements, more than {max}"),
            )
            .emit();
        }
    }
}

/// The loop a `break` or `continue` acts on, if it is a loop.
fn target(jump: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let label = jump.child_tokens().find(|t| NAME_TOKENS.contains(t.kind()));
    for ancestor in jump.ancestors() {
        if is_body(ancestor) {
            return None;
        }
        if let Some(label) = label {
            if ancestor.kind() == LABELED_STMT
                && ancestor.first_token().is_some_and(|t| t.text() == label.text())
            {
                return ancestor.children().last().filter(|s| LOOPS.contains(&s.kind()));
            }
        } else {
            if LOOPS.contains(&ancestor.kind()) {
                return Some(ancestor);
            }
            if jump.kind() == BREAK_STMT && (ancestor.kind() == SWITCH_STMT || ancestor.kind() == SWITCH_EXPR)
            {
                return None;
            }
        }
    }
    None
}
