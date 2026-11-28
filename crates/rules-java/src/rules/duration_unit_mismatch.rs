use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::ARG_LIST;
use tx0_rule::{Context, Rule, Triggers};

use super::facts::constant_of;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered, unparen};

/// `executor.schedule(task, timeout.toMillis(), TimeUnit.SECONDS)` waits a thousand times
/// longer than meant: the amount is converted to milliseconds and then read as seconds.
/// Methods that take an amount and a `TimeUnit` read the amount in that unit, as the
/// `java.util.concurrent` documentation says.
///
/// Reported is an argument `d.toMillis()`, `toNanos()`, `toSeconds()`, `getSeconds()`,
/// `toMinutes()`, `toHours()` or `toDays()` followed directly by a `TimeUnit` constant of
/// another unit.
pub(crate) struct DurationUnitMismatch(RuleInfo);

impl DurationUnitMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "duration-unit-mismatch",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an amount converted to one time unit is passed together with another TimeUnit",
        ))
    }
}

impl Default for DurationUnitMismatch {
    fn default() -> Self {
        Self::new()
    }
}

const CONVERSIONS: [(&str, &str); 7] = [
    ("toNanos", "NANOSECONDS"),
    ("toMillis", "MILLISECONDS"),
    ("toSeconds", "SECONDS"),
    ("getSeconds", "SECONDS"),
    ("toMinutes", "MINUTES"),
    ("toHours", "HOURS"),
    ("toDays", "DAYS"),
];

impl Rule for DurationUnitMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ARG_LIST])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for args in cx.nodes_of(ARG_LIST) {
            let list: Vec<_> = args.children().collect();
            for pair in list.windows(2) {
                let Some(unit) = constant_of(&scopes, pair[1], "java.util.concurrent.TimeUnit") else {
                    continue;
                };
                let Some(call) = Call::of(unparen(pair[0])) else { continue };
                if call.arg_count() != 0 || call.receiver.is_none() {
                    continue;
                }
                let Some((method, expected)) = CONVERSIONS.iter().find(|(m, _)| call.named(m)) else {
                    continue;
                };
                if expected.as_bytes() != unit && !recovered(args) {
                    let unit = String::from_utf8_lossy(unit).into_owned();
                    found.push((
                        pair[1],
                        format!("the amount comes from `{method}()` but is read as `TimeUnit.{unit}`"),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
