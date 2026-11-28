use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BREAK_STMT, CONTINUE_STMT, SWITCH_STMT};

use super::info;
use crate::syntax::LOOPS;

/// Each `break` and `continue` is another way out of the loop body. With several, the
/// conditions under which the code after them runs have to be pieced together from all of
/// them; a clearer condition or a function that returns reads better.
///
/// Reported are loops whose body, outside nested loops, switches and functions, has more
/// than one `break` or `continue` that belongs to the loop.
pub(crate) struct LoopWithSeveralExits(RuleInfo);

impl LoopWithSeveralExits {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-with-several-exits",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a loop body leaves the iteration or the loop with more than one `break` or `continue`",
        ))
    }
}

impl Default for LoopWithSeveralExits {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopWithSeveralExits {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let loops: Vec<_> = LOOPS.iter().flat_map(|k| cx.nodes_of(*k)).collect();
        for stmt in loops {
            let Some(body) = stmt.children().last() else { continue };
            let exits = crate::syntax::own_descendants(body)
                .into_iter()
                .filter(|n| {
                    n.kind() == CONTINUE_STMT
                        || (n.kind() == BREAK_STMT
                            && !n.ancestors().take_while(|a| *a != stmt).any(|a| a.kind() == SWITCH_STMT))
                })
                .filter(|n| {
                    n.first_child().is_none()
                        && !n
                            .ancestors()
                            .take_while(|a| *a != stmt)
                            .skip(1)
                            .any(|a| LOOPS.contains(&a.kind()))
                })
                .count();
            if exits > 1 {
                let Some(keyword) = stmt.first_token() else { continue };
                cx.report_span(
                    crate::syntax::token_span(keyword),
                    crate::symbol(stmt),
                    format!("this loop has {exits} `break` and `continue` statements"),
                )
                .emit();
            }
        }
    }
}
