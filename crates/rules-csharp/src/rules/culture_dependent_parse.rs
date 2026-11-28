use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `double.Parse("1.5")` gives 1.5 under an English culture and 15 under a German one, where
/// the comma is the decimal separator. Text from files, protocols and configuration needs
/// `CultureInfo.InvariantCulture`; text typed by the user needs the user's culture, given
/// explicitly. The rule reports `Parse` of `double`, `float`, `decimal` and `DateTime`, and of
/// `DateTimeOffset`, with a single argument.
pub(crate) struct CultureDependentParse(RuleInfo);

impl CultureDependentParse {
    pub(crate) fn new() -> Self {
        Self(info(
            "culture-dependent-parse",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a number or date is parsed with the culture of the current thread, so the same text parses differently on other machines",
        ))
    }
}

impl Default for CultureDependentParse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CultureDependentParse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Parse"]) {
            let types =
                ["double", "float", "decimal", "DateTime", "DateTimeOffset", "Double", "Single", "Decimal"];
            if call.receiver_is(&types) && call.arg_count() == 1 {
                let ty =
                    call.receiver.map(|r| String::from_utf8_lossy(r.text()).into_owned()).unwrap_or_default();
                cx.report(call.node, format!("`{ty}.Parse` uses the culture of the current thread"))
                    .note("pass a culture, such as `CultureInfo.InvariantCulture`")
                    .emit();
            }
        }
    }
}
