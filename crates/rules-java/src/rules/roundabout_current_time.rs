use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_rule::replace;

use super::support::{calls_named, news_of};
use crate::syntax::{Call, unparen};

/// `Instant.ofEpochMilli(System.currentTimeMillis())` is `Instant.now()` with less
/// precision, and `new Date(System.currentTimeMillis())` is `new Date()`.
///
/// The fix writes the single call.
pub(crate) struct RoundaboutCurrentTime(RuleInfo);

impl RoundaboutCurrentTime {
    pub(crate) fn new() -> Self {
        Self(info(
            "roundabout-current-time",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the current time is built in two steps, such as `Instant.ofEpochMilli(System.currentTimeMillis())`, where one call gives it",
        ))
    }
}

impl Default for RoundaboutCurrentTime {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoundaboutCurrentTime {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let current = |n: tx0_syntax::SyntaxNode<'_>| {
            Call::of(unparen(n)).is_some_and(|c| {
                c.named("currentTimeMillis") && c.receiver.is_some_and(|r| r.text() == b"System")
            })
        };
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["ofEpochMilli"]) {
            if call.receiver.is_some_and(|r| r.text() == b"Instant")
                && call.arg_count() == 1
                && call.arguments().next().is_some_and(current)
            {
                found.push((node, "Instant.now()"));
            }
        }
        for node in news_of(cx, &["Date"]) {
            let Some(args) = node.child(tx0_java::kind::ARG_LIST) else { continue };
            let mut items = args.children();
            if let (Some(only), None) = (items.next(), items.next())
                && current(only)
                && node.child(tx0_java::kind::CLASS_BODY).is_none()
            {
                found.push((node, "new Date()"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, text) in found {
            cx.report(node, format!("`{text}` gives the current time in one call"))
                .fix(Applicability::Safe, "use the single call", vec![replace(node, text)])
                .emit();
        }
    }
}
