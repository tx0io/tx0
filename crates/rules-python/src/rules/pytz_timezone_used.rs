use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use crate::api::calls_named;

use super::info;

/// `pytz` time zones give wrong offsets when passed as `tzinfo` and need extra calls around
/// arithmetic. Since Python 3.9, `zoneinfo.ZoneInfo("Europe/Berlin")` follows the standard
/// `datetime` rules directly.
///
/// Reported only where the project requires Python 3.9 or later.
pub(crate) struct PytzTimezoneUsed(RuleInfo);

impl PytzTimezoneUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "pytz-timezone-used",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "time zones come from `pytz`, which needs `localize` and `normalize` to be correct, where the standard `zoneinfo` works with plain `datetime`",
        ))
    }
}

impl Default for PytzTimezoneUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PytzTimezoneUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::version::at_least(cx, 9) {
            return;
        }
        if !cx.text_has("pytz") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["pytz.timezone"]) {
            cx.report(call, "`zoneinfo.ZoneInfo` gives this time zone without `localize`").emit();
        }
    }
}
