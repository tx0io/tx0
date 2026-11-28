use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{asserted, calls_named, one_line};

/// `x.Equals(null)` throws `NullReferenceException` when `x` is null and is false otherwise,
/// so it never tells whether `x` is null. `x is null` was meant.
pub(crate) struct EqualsNull(RuleInfo);

impl EqualsNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-null",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Equals(null)` is called on a value, which is either false or throws",
        ))
    }
}

impl Default for EqualsNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Equals"]) {
            if call.arg_count() != 1
                || call.receiver.is_none()
                || call.receiver_is(&["object", "Object", "base"])
                || asserted(call.node)
            {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            if arg.kind() == LITERAL && arg.text() == b"null" {
                let shown = one_line(cx, call.node);
                cx.report(
                    call.node,
                    format!("`{shown}` is false or throws, and never tells whether the value is null"),
                )
                .note("use `is null` to test for null")
                .emit();
            }
        }
    }
}
