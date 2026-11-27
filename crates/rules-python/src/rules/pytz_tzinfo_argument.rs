use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, callee, calls_named};
use crate::syntax::unparen;

/// `datetime(2024, 5, 1, tzinfo=pytz.timezone("Europe/Berlin"))`: a `pytz` zone passed
/// as `tzinfo` uses the zone's first entry in the time zone database, its local mean
/// time, which is off by minutes from the real offset (`+00:53` for Berlin). `pytz` zones
/// are meant to be applied with `zone.localize(naive)`; `zoneinfo.ZoneInfo` works as
/// `tzinfo` directly.
pub(crate) struct PytzTzinfoArgument(RuleInfo);

impl PytzTzinfoArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "pytz-tzinfo-argument",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `pytz` time zone is passed as `tzinfo`, which gives a wrong offset",
        ))
    }
}

impl Default for PytzTzinfoArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PytzTzinfoArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["datetime.datetime", "datetime.time", "datetime.datetime.replace"];
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(zone) = Args::of(call).and_then(|a| a.keyword("tzinfo")).map(unparen) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            if zone.kind() != CALL_EXPR || callee(scopes, zone).is_none_or(|q| q != "pytz.timezone") {
                continue;
            }
            cx.report(zone, "a `pytz` zone as `tzinfo` uses its local mean time, which is off by minutes")
                .note("use `zone.localize(...)`, or `zoneinfo.ZoneInfo`")
                .emit();
        }
    }
}
