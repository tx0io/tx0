use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// `"TITLE".toLowerCase()` gives `"tıtle"` with a dotless i under a Turkish default locale,
/// and comparisons with keywords or identifiers then fail. `toLowerCase(Locale.ROOT)` gives
/// the same result everywhere.
///
/// Reported is `toLowerCase()` or `toUpperCase()` without arguments on a receiver that is
/// not a `Character` call.
pub(crate) struct LocaleFreeCaseChange(RuleInfo);

impl LocaleFreeCaseChange {
    pub(crate) fn new() -> Self {
        Self(info(
            "locale-free-case-change",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a string changes case without a locale, so the result depends on the default locale of the machine",
        ))
    }
}

impl Default for LocaleFreeCaseChange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocaleFreeCaseChange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["toLowerCase", "toUpperCase"]) {
            if call.arg_count() == 0 && call.receiver.is_some_and(|r| r.text() != b"Character") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this case change follows the default locale of the machine").emit();
        }
    }
}
