use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, imports};

/// `DateUtils.truncate` works on `Date` and `Calendar`, with their time zone pitfalls.
/// `truncatedTo` of `Instant`, `LocalDateTime` or `ZonedDateTime` does the same on types
/// that state their zone.
///
/// Reported is `DateUtils.truncate` where `DateUtils` is imported from Apache Commons Lang.
pub(crate) struct CommonsDateTruncate(RuleInfo);

impl CommonsDateTruncate {
    pub(crate) fn new() -> Self {
        Self(info(
            "commons-date-truncate",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "dates are truncated with Apache Commons `DateUtils`, where `truncatedTo` of `java.time` does it on the newer types",
        ))
    }
}

impl Default for CommonsDateTruncate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommonsDateTruncate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imported = imports(cx)
            .iter()
            .any(|i| i.path.starts_with("org.apache.commons.lang") && i.path.ends_with(".time.DateUtils"));
        if !imported {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["truncate"]) {
            if call.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"DateUtils")
            {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`truncatedTo` of java.time truncates without Date and Calendar").emit();
        }
    }
}
