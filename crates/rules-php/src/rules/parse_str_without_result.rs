use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls};

/// `parse_str($query)` with one argument wrote the parsed values into local variables,
/// which let a query string set any variable. PHP 8 removed that form, and the call now
/// fails; the second argument, an array to fill, is required.
pub(crate) struct ParseStrWithoutResult(RuleInfo);

impl ParseStrWithoutResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "parse-str-without-result",
            Tier::Default,
            Level::Error,
            &["bug", "security", "cwe-621"],
            "`parse_str` is called without the array for its result",
        ))
    }
}

impl Rule for ParseStrWithoutResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx)
            .filter(|c| matches!(c.name(), "parse_str" | "mb_parse_str") && c.arg_count() == 1)
            .collect();
        for call in found {
            if call.has_unusual_args() {
                continue;
            }
            let name = call.name().to_owned();
            cx.report(call.node, format!("`{name}` is called without a result array"))
                .note("PHP 8 requires the second argument; without it the call fails, and older versions set local variables from the input")
                .emit();
        }
    }
}
