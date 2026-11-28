use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{callee, callee_name};

/// Characters such as emoji take two UTF-16 code units. `charCodeAt` returns one half of
/// such a pair and `String.fromCharCode` builds strings from halves, so text handling with
/// them breaks on those characters. `codePointAt` and `String.fromCodePoint` work on whole
/// characters.
///
/// Reported are calls of `charCodeAt` and of `String.fromCharCode`.
pub(crate) struct CodeUnitStringMethod(RuleInfo);

impl CodeUnitStringMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-unit-string-method",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`charCodeAt` or `String.fromCharCode` works on UTF-16 code units, which splits characters outside the basic plane",
        ))
    }
}

impl Default for CodeUnitStringMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CodeUnitStringMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("harCode") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let name = callee_name(call);
            if name == Some("charCodeAt") || callee(call).is_some_and(|c| c.text() == b"String.fromCharCode")
            {
                let whole =
                    if name == Some("charCodeAt") { "`codePointAt`" } else { "`String.fromCodePoint`" };
                cx.report(call, format!("this works on UTF-16 code units; {whole} handles whole characters"))
                    .emit();
            }
        }
    }
}
