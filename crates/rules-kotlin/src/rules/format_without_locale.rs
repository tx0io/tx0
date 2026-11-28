use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `"%.2f".format(price)` writes `3,50` on a German device and `3.50` on an English one.
/// Text meant for machines, files or protocols gets a fixed locale, such as `Locale.ROOT`.
pub(crate) struct FormatWithoutLocale(RuleInfo);

impl FormatWithoutLocale {
    pub(crate) fn new() -> Self {
        Self(info(
            "number-format-without-locale",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "numbers are formatted with `String.format` or `format` without a locale, so the output changes with the device",
        ))
    }
}

impl Default for FormatWithoutLocale {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatWithoutLocale {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("format") {
                continue;
            }
            let (pattern, first_arg) = match call.receiver() {
                Some(r) if names(r, "String") => (call.args().first().copied(), call.args().first().copied()),
                Some(r) if string_value(r).is_some() => (Some(r), call.args().first().copied()),
                _ => continue,
            };
            let Some(pattern) = pattern.and_then(string_value) else { continue };
            let numeric =
                ["%d", "%f", "%e", "%g", "%,"].iter().any(|p| pattern.contains(p)) || pattern.contains("%.");
            let with_locale = first_arg.is_some_and(|a| text(a).contains("Locale"));
            if !numeric || with_locale {
                continue;
            }
            cx.report(call.callee, "numbers are formatted in the default locale of the device")
                .note("pass a locale, such as `Locale.ROOT`")
                .emit();
        }
    }
}
