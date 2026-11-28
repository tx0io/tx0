use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{CLASSES, FUNCTIONS};

/// `return`, `break` or `continue` in a `finally` block replaces whatever the `try` was
/// doing: an exception in flight is discarded, and a value returned by the `try` is
/// replaced. A loop inside the `finally` that the jump stays in is fine.
pub(crate) struct FinallyJump(RuleInfo);

impl FinallyJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "finally-jump",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a finally block returns or jumps out, which discards an exception in flight",
        ))
    }
}

impl Rule for FinallyJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let jumps: Vec<_> =
            [RETURN_STMT, BREAK_STMT, CONTINUE_STMT].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for jump in jumps {
            let mut in_loop = false;
            let mut found = None;
            for a in jump.ancestors() {
                let kind = a.kind();
                if FUNCTIONS.contains(&kind) || CLASSES.contains(&kind) {
                    break;
                }
                if matches!(kind, WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT | SWITCH_STMT) {
                    in_loop = true;
                }
                if kind == FINALLY_CLAUSE {
                    found = Some(a);
                    break;
                }
            }
            let Some(_) = found else { continue };
            if in_loop && jump.kind() != RETURN_STMT {
                continue;
            }
            let word = match jump.kind() {
                RETURN_STMT => "return",
                BREAK_STMT => "break",
                _ => "continue",
            };
            cx.report(jump, format!("`{word}` in a finally block"))
                .note("it discards any exception thrown in the try block and any value it returned")
                .emit();
        }
    }
}
