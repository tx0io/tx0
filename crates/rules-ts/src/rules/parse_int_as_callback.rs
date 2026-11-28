use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name, unparen};

/// `map` calls its callback with the element, the index and the array. `parseInt` takes the
/// index as its radix, so `["1", "2", "3"].map(parseInt)` gives `[1, NaN, NaN]`.
/// `map(Number)` or `map((s) => parseInt(s, 10))` converts each element alone.
///
/// Reported are `map`, `forEach`, `filter`, `some`, `every`, `find` and `findIndex` calls
/// whose callback is `parseInt` or `Number.parseInt`.
pub(crate) struct ParseIntAsCallback(RuleInfo);

impl ParseIntAsCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "parse-int-as-callback",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`parseInt` is passed directly to `map`, which gives it the index as the radix",
        ))
    }
}

impl Default for ParseIntAsCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParseIntAsCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("parseInt") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(
                callee_name(call),
                Some("map" | "forEach" | "filter" | "some" | "every" | "find" | "findIndex" | "flatMap")
            ) {
                continue;
            }
            if let Some(callback) = arguments(call)
                .first()
                .map(|a| unparen(*a))
                .filter(|c| matches!(c.text(), b"parseInt" | b"Number.parseInt"))
            {
                cx.report(callback, "this callback receives the index as its radix").emit();
            }
        }
    }
}
