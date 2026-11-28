use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// `LocalDate.now()` answers in the JVM's default time zone, which differs between a
/// developer's laptop and a server, and reads the system clock, which tests cannot
/// control. `now(clock)` or `now(zone)` makes both explicit.
///
/// Reported is `now()` without arguments on `LocalDate`, `LocalDateTime`, `LocalTime`,
/// `ZonedDateTime`, `OffsetDateTime`, `OffsetTime`, `Year` and `YearMonth`.
pub(crate) struct NowWithoutZone(RuleInfo);

impl NowWithoutZone {
    pub(crate) fn new() -> Self {
        Self(info(
            "now-without-zone",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the current date or time is read with `now()` and no zone or clock, so it depends on the default zone of the machine and cannot be fixed in tests",
        ))
    }
}

impl Default for NowWithoutZone {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NowWithoutZone {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["now"]) {
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            let zoned = matches!(
                receiver,
                b"LocalDate"
                    | b"LocalDateTime"
                    | b"LocalTime"
                    | b"ZonedDateTime"
                    | b"OffsetDateTime"
                    | b"OffsetTime"
                    | b"Year"
                    | b"YearMonth"
            );
            if zoned && call.arg_count() == 0 {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this reads the default zone and the system clock").emit();
        }
    }
}
