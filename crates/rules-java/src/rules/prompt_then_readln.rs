use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::EXPR_STMT;

use super::support::calls_named;
use crate::syntax::Call;

/// `IO.print("Name: "); String name = IO.readln();` prints a prompt and then reads.
/// `IO.readln("Name: ")` does both, and keeps the two from drifting apart.
///
/// Reported is a statement that only calls `IO.print` or `IO.println` with one argument,
/// directly followed by a statement that calls `IO.readln()` without arguments.
pub(crate) struct PromptThenReadln(RuleInfo);

impl PromptThenReadln {
    pub(crate) fn new() -> Self {
        Self(info(
            "prompt-then-readln",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a prompt is printed with `IO.print` right before `IO.readln()`, which takes the prompt as its argument",
        ))
    }
}

impl Default for PromptThenReadln {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PromptThenReadln {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["print", "println"]) {
            let io = call.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"IO");
            if !io || call.arg_count() != 1 {
                continue;
            }
            let Some(stmt) = node.parent().filter(|p| p.kind() == EXPR_STMT) else { continue };
            let Some(next) = stmt.next_sibling() else { continue };
            let reads = next.descendants().filter_map(Call::of).any(|c| {
                c.named("readln")
                    && c.arg_count() == 0
                    && c.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"IO")
            });
            if reads {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`IO.readln` can print this prompt itself").emit();
        }
    }
}
