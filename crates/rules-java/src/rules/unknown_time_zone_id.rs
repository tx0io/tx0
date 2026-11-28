use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, string_value};

/// `TimeZone.getTimeZone` falls back to GMT for any id it cannot read instead of failing.
/// Ids such as `"UTC+2"`, `"CEST"` or `"utc"` look plausible and all mean GMT there.
/// `ZoneId.of` rejects them.
///
/// Reported is a string literal given to `TimeZone.getTimeZone` that is an offset written
/// after `UTC` or `UT`, a daylight-saving abbreviation such as `CEST` or `PDT`, or a well-known id
/// in the wrong case.
pub(crate) struct UnknownTimeZoneId(RuleInfo);

impl UnknownTimeZoneId {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-time-zone-id",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`TimeZone.getTimeZone` is given an id it does not know, so it silently returns GMT",
        ))
    }
}

impl Default for UnknownTimeZoneId {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownTimeZoneId {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getTimeZone"]) {
            if call.receiver.is_none_or(|r| r.text() != b"TimeZone") || call.arg_count() != 1 {
                continue;
            }
            let Some(id) = call.arguments().next().and_then(string_value) else { continue };
            if unknown(&id) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this zone id is unknown and silently becomes GMT").emit();
        }
    }
}

/// Whether a zone id is one that `TimeZone` does not know and maps to GMT.
fn unknown(id: &str) -> bool {
    let offset_after = |prefix: &str| id.strip_prefix(prefix).is_some_and(|r| r.starts_with(['+', '-']));
    if offset_after("UTC") || offset_after("UT") {
        return true;
    }
    let summer =
        ["CEST", "EEST", "WEST", "BST1", "EDT", "CDT", "MDT", "PDT", "AKDT", "HDT", "AEDT", "ACDT", "NZDT"];
    if summer.contains(&id) {
        return true;
    }
    let known = ["UTC", "GMT", "CET", "EET", "WET", "EST", "MST", "HST"];
    known.iter().any(|k| k.eq_ignore_ascii_case(id) && *k != id)
}
