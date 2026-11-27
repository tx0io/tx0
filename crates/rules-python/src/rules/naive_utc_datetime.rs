use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `datetime.utcnow()`, `datetime.utcfromtimestamp(ts)`: both return a naive datetime that
/// holds UTC time but does not say so, and most of the standard library takes naive
/// values as local time, so converting or comparing them goes wrong by the UTC offset.
/// Python 3.12 deprecated both. `datetime.now(timezone.utc)` and
/// `datetime.fromtimestamp(ts, timezone.utc)` return aware values.
pub(crate) struct NaiveUtcDatetime(RuleInfo);

impl NaiveUtcDatetime {
    pub(crate) fn new() -> Self {
        Self(info(
            "naive-utc-datetime",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`datetime.utcnow` or `utcfromtimestamp` makes a UTC time without a time zone",
        ))
    }
}

impl Default for NaiveUtcDatetime {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NaiveUtcDatetime {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["datetime.datetime.utcnow", "datetime.datetime.utcfromtimestamp"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let short = name.strip_prefix("datetime.").unwrap_or(&name);
            cx.report(
                call,
                format!("`{short}` returns UTC time in a datetime that says it has no time zone"),
            )
            .note("use `datetime.now(timezone.utc)` or pass `timezone.utc` to `fromtimestamp`")
            .emit();
        }
    }
}
