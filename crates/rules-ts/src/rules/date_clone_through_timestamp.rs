use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::syntax::{arguments, callee, member, unparen};

/// The `Date` constructor accepts another date and copies its time. Going through
/// `getTime()` or `valueOf()` adds a step that says nothing more.
///
/// Reported are `new Date(x.getTime())` and `new Date(x.valueOf())`.
pub(crate) struct DateCloneThroughTimestamp(RuleInfo);

impl DateCloneThroughTimestamp {
    pub(crate) fn new() -> Self {
        Self(info(
            "date-clone-through-timestamp",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a date is copied with `new Date(d.getTime())`, where `new Date(d)` does the same",
        ))
    }
}

impl Default for DateCloneThroughTimestamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DateCloneThroughTimestamp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("new Date(") {
            return;
        }
        for expr in cx.nodes_of(NEW_EXPR) {
            if callee(expr).is_none_or(|c| c.text() != b"Date") {
                continue;
            }
            let args = arguments(expr);
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            if arg.kind() == CALL_EXPR
                && arguments(arg).is_empty()
                && callee(arg).and_then(member).is_some_and(|(_, n)| n == "getTime" || n == "valueOf")
            {
                cx.report(expr, "`new Date(date)` copies a date without `getTime()`").emit();
            }
        }
    }
}
