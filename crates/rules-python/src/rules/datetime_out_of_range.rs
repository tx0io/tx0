use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use super::world_writable_mode::int_value;
use crate::api::{Args, calls_named};
use crate::syntax::unparen;

/// `datetime(2024, 13, 1)`, `time(24, 0)`: the constructors of `datetime` check their
/// fields and raise `ValueError` for a month outside 1 to 12, a day outside the month, an
/// hour of 24 or more, and so on. Written as literals, such values fail every time.
///
/// Checked are integer literals given to `datetime.datetime`, `datetime.date` and
/// `datetime.time`, by position or keyword. Days are checked against the month, with
/// February given 29 days only in leap years when the year is a literal too.
pub(crate) struct DatetimeOutOfRange(RuleInfo);

impl DatetimeOutOfRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "datetime-out-of-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a date or time is built from a literal field outside its range",
        ))
    }
}

impl Default for DatetimeOutOfRange {
    fn default() -> Self {
        Self::new()
    }
}

fn days_in(month: u32, year: Option<u32>) -> u32 {
    match month {
        2 => match year {
            Some(y) if !(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)) => 28,
            _ => 29,
        },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Rule for DatetimeOutOfRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["datetime.datetime", "datetime.date", "datetime.time"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let fields: &[(&str, u32, u32)] = if name == "datetime.time" {
                &[("hour", 0, 23), ("minute", 0, 59), ("second", 0, 59), ("microsecond", 0, 999_999)]
            } else {
                &[
                    ("year", 1, 9999),
                    ("month", 1, 12),
                    ("day", 1, 31),
                    ("hour", 0, 23),
                    ("minute", 0, 59),
                    ("second", 0, 59),
                    ("microsecond", 0, 999_999),
                ]
            };
            let value = |at: usize, field: &str| {
                args.get(at, field)
                    .map(unparen)
                    .filter(|n| n.kind() == LITERAL)
                    .and_then(int_value)
                    .map(|v| (v, args.get(at, field)))
            };
            let year = if name == "datetime.time" { None } else { value(0, "year").map(|(v, _)| v) };
            let month = if name == "datetime.time" { None } else { value(1, "month").map(|(v, _)| v) };
            for (at, &(field, low, high)) in fields.iter().enumerate() {
                if name == "datetime.date" && at > 2 {
                    break;
                }
                let Some((v, Some(node))) = value(at, field) else { continue };
                let high = if field == "day" {
                    month.filter(|m| (1..=12).contains(m)).map_or(high, |m| days_in(m, year))
                } else {
                    high
                };
                if v < low || v > high {
                    let short = name.strip_prefix("datetime.").unwrap_or(&name);
                    cx.report(node, format!("`{short}` refuses the {field} {v}, outside {low} to {high}, and raises `ValueError`"))
                        .emit();
                }
            }
        }
    }
}
