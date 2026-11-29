use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::{member_calls, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `items.empty();` as a statement asks whether the container is empty and drops the answer.
/// Removing the elements is `clear()`.
pub(crate) struct EmptyResultDiscarded(RuleInfo);

impl EmptyResultDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-result-discarded",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the result of `empty()` is dropped, though the call only tests the container and changes nothing",
        ))
    }
}

impl Default for EmptyResultDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyResultDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in member_calls(cx, &[b"empty"]) {
            let statement = call.call.parent().is_some_and(|p| p.kind() == EXPR_STMT);
            if !statement || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(call.call, format!("`{object}.empty()` tests the container and its result is dropped"))
                .note("`clear()` removes the elements")
                .emit();
        }
    }
}
