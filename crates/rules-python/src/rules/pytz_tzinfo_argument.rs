use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, IDENT, KEYWORD_ARG};
use tx0_rule::{Context, Rule};

use crate::calls::callee_path;
use crate::scope::Scopes;

use super::info;

/// A `pytz` time zone does not know its offset until `localize` picks one for a date. Passed
/// directly as `tzinfo=` to `datetime(...)` or `replace`, it uses the first offset in its
/// history, the local mean time, so `Europe/Berlin` comes out as +00:53. `tz.localize(dt)`
/// gives the right offset, and so does `zoneinfo.ZoneInfo`, which can be passed as `tzinfo`.
/// Reported are `tzinfo=` arguments that call `pytz.timezone`.
pub(crate) struct PytzTzinfoArgument(RuleInfo);

impl PytzTzinfoArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "pytz-tzinfo-argument",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `pytz` time zone is passed as `tzinfo`, which gives the zone's historical local mean time offset",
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
        for arg in cx.nodes_of(KEYWORD_ARG) {
            if arg.child_token(IDENT).is_none_or(|t| t.text() != b"tzinfo") {
                continue;
            }
            let Some(value) = arg.children().last().filter(|v| v.kind() == CALL_EXPR) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee_path(scopes, value).as_deref() == Some("pytz.timezone") {
                cx.report(value, "a `pytz` zone passed as `tzinfo` uses its local mean time offset; `localize` picks the right one")
                    .emit();
            }
        }
    }
}
