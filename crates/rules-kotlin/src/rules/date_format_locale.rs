use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SimpleDateFormat("yyyy-MM-dd")` formats with the default locale, which may use other digits
/// or calendars, so text meant for machines, file names or protocols differs between devices.
/// Passing `Locale.ROOT`, or the user's locale for text meant for people, says which is meant.
pub(crate) struct DateFormatLocale(RuleInfo);

impl DateFormatLocale {
    pub(crate) fn new() -> Self {
        Self(info(
            "date-format-without-locale",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `SimpleDateFormat` is created without a locale, so the output changes with the device",
        ))
    }
}

impl Default for DateFormatLocale {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DateFormatLocale {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || call.name() != Some("SimpleDateFormat")
                || call.arg_count() != 1
            {
                continue;
            }
            cx.report(node, "the date format uses the default locale")
                .note("pass a locale, such as `Locale.ROOT` for machine-readable text")
                .emit();
        }
    }
}
