use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `LocalDateTime` has no time zone, so `Duration.between` of two of them counts wall-clock
/// time: across a daylight saving change, the result is an hour too long or too short.
/// `Instant` or `ZonedDateTime` count real elapsed time.
///
/// Reported is `Duration.between` or `between` of a `ChronoUnit` whose arguments include
/// `LocalDateTime.now(...)` or a variable declared as `LocalDateTime`.
pub(crate) struct LocalTimeDuration(RuleInfo);

impl LocalTimeDuration {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-time-duration",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a duration is measured between local date-times, which ignore daylight saving changes and come out an hour off around them",
        ))
    }
}

impl Default for LocalTimeDuration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalTimeDuration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["between"]) {
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            if receiver != b"Duration" && !receiver.starts_with(b"ChronoUnit.") {
                continue;
            }
            let local = call.arguments().map(unparen).any(|a| {
                Call::of(a).is_some_and(|c| {
                    c.named("now") && c.receiver.is_some_and(|r| r.text() == b"LocalDateTime")
                }) || scopes.variable_of(a).and_then(|v| v.ty).and_then(crate::decl::simple_name)
                    == Some(b"LocalDateTime")
            });
            if local && call.arg_count() == 2 {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this duration ignores daylight saving changes").emit();
        }
    }
}
