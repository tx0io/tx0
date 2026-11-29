use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A loop whose body ends with an unconditional `return`, `break` or `throw`, and has no
/// `continue`, never reaches a second pass. Either the jump is meant to be conditional or
/// the loop is an `if` in disguise.
pub(crate) struct LoopExitsFirstPass(RuleInfo);

impl LoopExitsFirstPass {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-ends-in-first-pass",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the body of a loop always ends with `return`, `break` or `throw`, so it runs at most once",
        ))
    }
}

impl Default for LoopExitsFirstPass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopExitsFirstPass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FOR_STMT, WHILE_STMT, DO_WHILE_STMT] {
            for node in cx.nodes_of(kind) {
                let Some(body) = node.child(BLOCK) else { continue };
                let Some(last) = statements(body).last().copied() else { continue };
                let exits = match last.kind() {
                    RETURN_EXPR | THROW_EXPR => true,
                    BREAK_EXPR => last.child_token(AT).is_none(),
                    _ => false,
                };
                if !exits || body.descendants().any(|d| d.kind() == CONTINUE_EXPR) {
                    continue;
                }
                let keyword = node.first_token().map_or("loop", token_text).to_owned();
                cx.report(last, format!("the `{keyword}` loop always stops here in its first pass"))
                    .note("make the jump conditional, or replace the loop with an `if`")
                    .emit();
            }
        }
    }
}
