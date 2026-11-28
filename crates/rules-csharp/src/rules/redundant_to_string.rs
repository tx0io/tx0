use crate::syntax::calls_named;
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Calling `ToString()` on a string returns the same string; it only adds noise and, on a
/// variable that may be null, an exception.
pub(crate) struct RedundantToString(RuleInfo);

impl RedundantToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-to-string",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`ToString()` is called on something that is already a string",
        ))
    }
}

impl Default for RedundantToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["ToString"]) {
            let Some(receiver) = call.receiver else { continue };
            if call.arg_count() == 0 && type_of(receiver).as_deref() == Some("string") {
                cx.report(call.node, "`ToString()` is called on a string").emit();
            }
        }
    }
}
