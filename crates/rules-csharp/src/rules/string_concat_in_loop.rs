use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, NAME_REF};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{in_loop, operation, text};
use crate::types::declared_type;

/// Strings are immutable, so `text += part` copies everything built so far each time: a loop
/// of n rounds does work quadratic in n. A `StringBuilder`, or `string.Join` over the parts,
/// appends in place. Only variables declared as `string` are considered.
pub(crate) struct StringConcatInLoop(RuleInfo);

impl StringConcatInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-concat-in-loop",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a string is built with `+=` inside a loop, which copies it every round",
        ))
    }
}

impl Default for StringConcatInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringConcatInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "+=" || op.left.kind() != NAME_REF || !in_loop(assign) {
                continue;
            }
            if declared_type(op.left).as_deref() == Some("string") {
                let shown = text(op.left);
                cx.report(assign, format!("`{shown}` is copied in every round of the loop"))
                    .note("use a `StringBuilder`")
                    .emit();
            }
        }
    }
}
