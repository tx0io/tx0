use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, BREAK_STMT, CONTINUE_STMT, DO_STMT, FOR_STMT, RETURN_STMT, THROW_STMT, WHILE_STMT,
};

use super::info;
use crate::syntax::{FUNCTIONS, LOOPS, recovered, statements, token_span};

/// ```text
/// for (let i = 0; i < items.length; i++) {
///   if (items[i].ok) return items[i];
///   return null;
/// }
/// ```
///
/// A loop whose body always leaves it, with `return`, `throw` or `break`, by the end of the
/// first pass never runs a second time. Usually the exit was meant to go after the loop, or
/// inside a condition.
///
/// `for`, `while` and `do` loops are reported when the last statement of their body is a
/// `return`, a `throw` or an unlabeled `break`, and no `continue` in the body applies to the
/// loop. `for-in` and `for-of`
/// loops, which are a known way to take the first entry of a collection, are left alone.
pub(crate) struct LoopRunsOnce(RuleInfo);

impl LoopRunsOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-runs-once",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop's body always leaves the loop on its first pass",
        ))
    }
}

impl Default for LoopRunsOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopRunsOnce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FOR_STMT, WHILE_STMT, DO_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(body) = stmt.children().find(|c| c.kind() == BLOCK) else { continue };
                let Some(last) = statements(body).last() else { continue };
                let exits = [RETURN_STMT, THROW_STMT].contains(&last.kind())
                    || (last.kind() == BREAK_STMT && last.first_child().is_none());
                if !exits {
                    continue;
                }
                if continues(body, stmt) || recovered(stmt) {
                    continue;
                }
                let Some(keyword) = stmt.first_token() else { continue };
                cx.report_span(
                    token_span(keyword),
                    crate::symbol(stmt),
                    "this loop leaves on its first pass and never repeats",
                )
                .emit();
            }
        }
    }
}

/// Whether a `continue` inside `body` applies to `loop_stmt`.
fn continues(body: SyntaxNode<'_>, loop_stmt: SyntaxNode<'_>) -> bool {
    body.descendants().filter(|n| n.kind() == CONTINUE_STMT).any(|c| {
        if c.first_child().is_some() {
            return true;
        }
        !c.ancestors()
            .take_while(|a| *a != loop_stmt)
            .any(|a| LOOPS.contains(&a.kind()) || FUNCTIONS.contains(&a.kind()))
    })
}
