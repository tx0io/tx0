use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls_named, one_line};

/// Calls of `Debug.Assert` are removed from release builds together with their arguments.
/// `Debug.Assert(queue.Remove(item))` therefore removes the item only in debug builds, and
/// the program behaves differently once released. Do the work first, then assert on its
/// result.
pub(crate) struct DebugAssertEffect(RuleInfo);

impl DebugAssertEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "debug-assert-effect",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the condition of `Debug.Assert` has an effect, which release builds drop",
        ))
    }
}

impl Default for DebugAssertEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DebugAssertEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const MUTATORS: [&str; 8] =
            ["Remove", "Add", "TryAdd", "TryRemove", "Dequeue", "Pop", "Push", "Enqueue"];
        for call in calls_named(cx, &["Assert"]) {
            if !call.receiver_is(&["Debug", "System.Diagnostics.Debug", "Trace"]) {
                continue;
            }
            let Some(cond) = call.arguments().next() else { continue };
            let effect = cond.descendants().find(|n| {
                n.kind() == ASSIGN_EXPR
                    || (n.kind() == PREFIX_EXPR || n.kind() == POSTFIX_EXPR)
                        && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
                    || Call::of(*n).is_some_and(|c| MUTATORS.iter().any(|m| c.named(m)))
            });
            if let Some(effect) = effect {
                let shown = one_line(cx, effect);
                cx.report(effect, format!("`{shown}` runs only in debug builds")).emit();
            }
        }
    }
}
