use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{constant_of, int_value};
use super::info;
use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::recovered;
use crate::types::names_class;

/// `calendar.set(Calendar.MONTH, 12)` asks for a thirteenth month: `Calendar` numbers
/// months from 0, and since it is lenient by default it silently moves on to January of
/// the next year. `LocalDate.of(2024, 13, 1)` and `LocalTime.of(24, 0)` throw a
/// `DateTimeException` instead.
///
/// Reported is an integer literal outside the range of its field: for `Calendar.set` with
/// one of the fields `MONTH`, `DAY_OF_MONTH`, `DAY_OF_WEEK`, `HOUR_OF_DAY`, `HOUR`,
/// `MINUTE`, `SECOND` and `MILLISECOND`, and for the month, day, hour, minute and second
/// given to `of` of `LocalDate`, `LocalTime`, `LocalDateTime`, `YearMonth` and `MonthDay`.
pub(crate) struct OutOfRangeDateField(RuleInfo);

impl OutOfRangeDateField {
    pub(crate) fn new() -> Self {
        Self(info(
            "out-of-range-date-field",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a month, day, hour, minute or second is set to a number outside its range",
        ))
    }
}

impl Default for OutOfRangeDateField {
    fn default() -> Self {
        Self::new()
    }
}

/// The fields of `Calendar` and their ranges.
const CALENDAR: [(&str, i64, i64); 8] = [
    ("MONTH", 0, 11),
    ("DAY_OF_MONTH", 1, 31),
    ("DAY_OF_WEEK", 1, 7),
    ("HOUR_OF_DAY", 0, 23),
    ("HOUR", 0, 11),
    ("MINUTE", 0, 59),
    ("SECOND", 0, 59),
    ("MILLISECOND", 0, 999),
];

const MONTH: (&str, i64, i64) = ("month", 1, 12);
const DAY: (&str, i64, i64) = ("day", 1, 31);
const HOUR: (&str, i64, i64) = ("hour", 0, 23);
const MINUTE: (&str, i64, i64) = ("minute", 0, 59);
const SECOND: (&str, i64, i64) = ("second", 0, 59);
const YEAR: (&str, i64, i64) = ("year", i64::MIN, i64::MAX);

impl Rule for OutOfRangeDateField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["set", "of"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["set", "of"]) {
            if recovered(node) {
                continue;
            }
            let args: Vec<_> = call.arguments().collect();
            if call.named("set") && args.len() == 2 {
                let field = constant_of(&scopes, args[0], "java.util.Calendar")
                    .or_else(|| constant_of(&scopes, args[0], "java.util.GregorianCalendar"));
                let Some(field) = field else { continue };
                let Some((name, low, high)) = CALENDAR.iter().find(|(n, ..)| n.as_bytes() == field) else {
                    continue;
                };
                if let Some(value) = int_value(args[1])
                    && (value < *low || value > *high)
                {
                    found
                        .push((args[1], format!("`Calendar.{name}` runs from {low} to {high}, not {value}")));
                }
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            let on = |class: &str| names_class(&scopes, receiver, class);
            let fields: &[(&str, i64, i64)] = if on("java.time.LocalDate") && args.len() == 3 {
                &[YEAR, MONTH, DAY]
            } else if on("java.time.LocalTime") && (2..=4).contains(&args.len()) {
                &[HOUR, MINUTE, SECOND]
            } else if on("java.time.LocalDateTime") && (5..=7).contains(&args.len()) {
                &[YEAR, MONTH, DAY, HOUR, MINUTE, SECOND]
            } else if on("java.time.YearMonth") && args.len() == 2 {
                &[YEAR, MONTH]
            } else if on("java.time.MonthDay") && args.len() == 2 {
                &[MONTH, DAY]
            } else {
                continue;
            };
            for (arg, (name, low, high)) in args.iter().zip(fields) {
                if let Some(value) = int_value(*arg)
                    && (value < *low || value > *high)
                {
                    found.push((*arg, format!("the {name} runs from {low} to {high}, not {value}")));
                }
            }
        }
        for (arg, message) in found {
            cx.report(arg, message).emit();
        }
    }
}
