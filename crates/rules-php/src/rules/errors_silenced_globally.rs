use tx0_rule::Context;

use super::settings::{ini_settings, off};
use crate::syntax::{calls, int_value};

rule! {
    /// `error_reporting(0)` or `ini_set('log_errors', 0)`: turning off error reporting or
    /// logging for the whole script hides the warnings that show a bug or an attack, also
    /// from the logs. Hide errors from visitors with `display_errors` and keep logging
    /// them.
    ErrorsSilencedGlobally,
    "errors-silenced-globally",
    Strict,
    Warning,
    ["security", "cwe-778"],
    "error reporting or logging is turned off for the whole script",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("error_reporting") && !cx.text().contains("log_errors") {
        return;
    }
    let mut found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "error_reporting" && c.arg(0).and_then(int_value) == Some(0))
        .map(|c| c.node)
        .collect();
    found.extend(
        ini_settings(cx)
            .into_iter()
            .filter(|(_, name, value)| {
                matches!(name.as_str(), "log_errors" | "error_reporting") && off(*value)
            })
            .map(|(call, _, _)| call),
    );
    for call in found {
        cx.report(call, "errors are no longer reported or logged")
            .note("hide errors from visitors, but keep logging them")
            .emit();
    }
}
