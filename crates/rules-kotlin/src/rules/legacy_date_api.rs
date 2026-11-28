use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Date` and `Calendar` are mutable, mix up dates with instants and count months from 0.
/// `java.time` (`Instant`, `LocalDate`, `ZonedDateTime`) replaced them in Java 8 and on
/// Android through desugaring.
pub(crate) struct LegacyDateApi(RuleInfo);

impl LegacyDateApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-date-api",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`java.util.Date` or `Calendar` is used where `java.time` offers immutable types",
        ))
    }
}

impl Default for LegacyDateApi {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyDateApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imports = Imports::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let legacy = match call.name() {
                Some("Date") => call.callee.kind() == NAME_REF && imports.may_refer("Date", "java.util.Date"),
                Some("getInstance") => {
                    call.receiver().is_some_and(|r| names(r, "Calendar"))
                        && imports.may_refer("Calendar", "java.util.Calendar")
                }
                Some("GregorianCalendar") => call.callee.kind() == NAME_REF,
                _ => false,
            };
            if !legacy {
                continue;
            }
            cx.report(call.callee, format!("`{}` is a legacy date type", one_line(call.callee)))
                .note("use the types of `java.time`")
                .emit();
        }
    }
}
