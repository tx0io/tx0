use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};
use tx0_ts::kind::{BLOCK, CONTINUE_STMT, RETURN_STMT};

use super::{info, shape};
use crate::syntax::LOOPS;

/// A `return;` as the last statement of a function, or a `continue;` as the last statement
/// of a loop body, jumps to where the code goes next anyway. It adds a line that a reader
/// has to check for a purpose it does not have.
///
/// Only a `return` without a value and a `continue` without a label count, as the last
/// statement directly in the body block, after other statements: a body that holds nothing
/// but `return;` is a deliberate no-op. The fix, which is safe, removes the statement.
pub(crate) struct PointlessFinalJump(RuleInfo);

impl PointlessFinalJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointless-final-jump",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `return` or `continue` at the end of its body changes nothing",
        ))
    }
}

impl Default for PointlessFinalJump {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointlessFinalJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let jumps: Vec<_> = cx.nodes_of(RETURN_STMT).chain(cx.nodes_of(CONTINUE_STMT)).collect();
        for jump in jumps {
            if jump.first_child().is_some() {
                continue;
            }
            let Some(block) = jump.parent().filter(|b| b.kind() == BLOCK) else { continue };
            // A body that is only `return;` marks a deliberate no-op, as in a stub.
            if block.children().last() != Some(jump) || block.first_child() == Some(jump) {
                continue;
            }
            let Some(owner) = block.parent() else { continue };
            let pointless = if jump.kind() == RETURN_STMT {
                shape::is_function(owner)
            } else {
                LOOPS.contains(&owner.kind())
            };
            if !pointless {
                continue;
            }
            let word = if jump.kind() == RETURN_STMT { "return" } else { "continue" };
            cx.report(jump, format!("this `{word}` is the last statement of its body and changes nothing"))
                .fix(Applicability::Safe, format!("remove the `{word}`"), vec![replace(jump, "")])
                .emit();
        }
    }
}
