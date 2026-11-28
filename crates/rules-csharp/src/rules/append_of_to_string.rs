use crate::syntax::{Call, calls_named, unparen};
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Append` has overloads for numbers, characters and other values that write them straight
/// into the builder; `Append(x.ToString())` creates a temporary string first. Calls of
/// `ToString` with a format argument are left alone.
pub(crate) struct AppendOfToString(RuleInfo);

impl AppendOfToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-of-to-string",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`StringBuilder.Append` is given the result of `ToString()`, which allocates a string the builder did not need",
        ))
    }
}

impl Default for AppendOfToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendOfToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Append"]) {
            let Some(receiver) = call.receiver else { continue };
            let builder = type_of(receiver).is_some_and(|t| t.ends_with("StringBuilder"))
                || receiver.text().ends_with(b"sb")
                || receiver.text().ends_with(b"builder");
            if !builder || call.arg_count() != 1 {
                continue;
            }
            let Some(inner) = call.arguments().next().map(unparen).and_then(Call::of) else { continue };
            if inner.named("ToString") && inner.arg_count() == 0 && inner.receiver.is_some() {
                cx.report(inner.node, "`ToString()` makes a string that `Append` does not need").emit();
            }
        }
    }
}
