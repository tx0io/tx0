use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::TRUE_KW;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, int_value, literal_keyword, string_value};

/// `ini_set('display_errors', '1')`: error messages printed into the page show paths,
/// queries and values to every visitor. Errors belong in a log in production.
pub(crate) struct ErrorsDisplayed(RuleInfo);

impl ErrorsDisplayed {
    pub(crate) fn new() -> Self {
        Self(info(
            "errors-displayed",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-209"],
            "PHP is set to print error messages into the page",
        ))
    }
}

impl Rule for ErrorsDisplayed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = calls(cx)
            .filter(|c| c.name() == "ini_set")
            .filter(|c| {
                c.arg(0)
                    .and_then(string_value)
                    .is_some_and(|s| s == "display_errors" || s == "display_startup_errors")
            })
            .filter(|c| {
                c.arg(1).is_some_and(|v| {
                    string_value(v).is_some_and(|s| {
                        matches!(s.to_ascii_lowercase().as_str(), "1" | "on" | "true" | "stdout")
                    }) || int_value(v) == Some(1)
                        || literal_keyword(v) == Some(TRUE_KW)
                })
            })
            .map(|c| c.node)
            .collect();
        for node in found {
            cx.report(node, "error messages are printed into the page")
                .note("they show paths and values to visitors; log errors instead")
                .emit();
        }
    }
}
