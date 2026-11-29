use crate::syntax::{calls_named, string_value};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Without placeholders or arguments, `string.Format("text")` returns its argument, after
/// parsing it; braces in it still have to be doubled. The literal alone says the same.
pub(crate) struct FormatWithoutPlaceholders(RuleInfo);

impl FormatWithoutPlaceholders {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-without-placeholders",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`string.Format` is given a format string without placeholders and no arguments",
        ))
    }
}

impl Default for FormatWithoutPlaceholders {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatWithoutPlaceholders {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Format"]) {
            if !call.receiver_is(&["string", "String"]) || call.arg_count() != 1 {
                continue;
            }
            if call.arguments().next().and_then(string_value).is_some_and(|s| !s.contains('{')) {
                cx.report(call.node, "`string.Format` has nothing to format").emit();
            }
        }
    }
}
