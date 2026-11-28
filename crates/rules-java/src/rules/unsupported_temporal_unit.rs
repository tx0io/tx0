use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{constant_of, has_class};
use super::info;
use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::recovered;

/// `Instant.now().plus(1, ChronoUnit.MONTHS)` throws an `UnsupportedTemporalTypeException`:
/// an `Instant` is a point on the time line without a calendar, so units that need one,
/// from weeks up, do not apply to it. The `java.time` documentation lists the units each
/// type takes: a `Duration` is made of seconds and nanoseconds, so `get` takes only those
/// two and `of` and `plus` take no unit longer than a day; a `LocalDate` has no time of
/// day and a `LocalTime` no date.
///
/// Reported is a `ChronoUnit` constant given to one of these methods, on a variable of the
/// type or on the result of one of its factory methods, when the type does not support it.
pub(crate) struct UnsupportedTemporalUnit(RuleInfo);

impl UnsupportedTemporalUnit {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-chrono-unit",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a date or time value is given a ChronoUnit it does not support, which throws",
        ))
    }
}

impl Default for UnsupportedTemporalUnit {
    fn default() -> Self {
        Self::new()
    }
}

const TIME_UNITS: [&str; 7] = ["NANOS", "MICROS", "MILLIS", "SECONDS", "MINUTES", "HOURS", "HALF_DAYS"];
const DATE_UNITS: [&str; 8] =
    ["DAYS", "WEEKS", "MONTHS", "YEARS", "DECADES", "CENTURIES", "MILLENNIA", "ERAS"];

impl Rule for UnsupportedTemporalUnit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["plus", "minus", "truncatedTo", "get", "of"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["plus", "minus", "truncatedTo", "get", "of"]) {
            if recovered(node) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            let Some(unit_arg) = call.arguments().last() else { continue };
            let Some(unit) = constant_of(&scopes, unit_arg, "java.time.temporal.ChronoUnit") else {
                continue;
            };
            let unit = std::str::from_utf8(unit).unwrap_or("");
            let count = call.arg_count();
            let two = count == 2;
            let instant = || {
                has_class(
                    &scopes,
                    receiver,
                    "java.time.Instant",
                    &["now", "ofEpochMilli", "ofEpochSecond", "parse"],
                )
            };
            let duration = || {
                has_class(
                    &scopes,
                    receiver,
                    "java.time.Duration",
                    &[
                        "ofDays",
                        "ofHours",
                        "ofMinutes",
                        "ofSeconds",
                        "ofMillis",
                        "ofNanos",
                        "between",
                        "parse",
                    ],
                )
            };
            let duration_class = || crate::types::names_class(&scopes, receiver, "java.time.Duration");
            let date =
                || has_class(&scopes, receiver, "java.time.LocalDate", &["now", "of", "parse", "ofEpochDay"]);
            let time = || has_class(&scopes, receiver, "java.time.LocalTime", &["now", "of", "parse"]);
            let long = DATE_UNITS[1..].contains(&unit);
            let (what, bad) = if call.named("of") {
                if !two || !duration_class() {
                    continue;
                }
                ("`Duration.of`", long)
            } else if call.named("get") {
                if count != 1 || !duration() {
                    continue;
                }
                ("`Duration.get`", unit != "SECONDS" && unit != "NANOS")
            } else if call.named("truncatedTo") {
                if count != 1 {
                    continue;
                }
                if instant() {
                    ("an `Instant`", long)
                } else if duration() {
                    ("a `Duration`", long)
                } else if time() {
                    ("a `LocalTime`", long)
                } else {
                    continue;
                }
            } else {
                if !two {
                    continue;
                }
                if instant() {
                    ("an `Instant`", long)
                } else if duration() {
                    ("a `Duration`", long)
                } else if date() {
                    ("a `LocalDate`", TIME_UNITS.contains(&unit))
                } else if time() {
                    ("a `LocalTime`", DATE_UNITS.contains(&unit))
                } else {
                    continue;
                }
            };
            if bad {
                found
                    .push((unit_arg, format!("{what} does not support `ChronoUnit.{unit}`, so this throws")));
            }
        }
        for (arg, message) in found {
            cx.report(arg, message).emit();
        }
    }
}
