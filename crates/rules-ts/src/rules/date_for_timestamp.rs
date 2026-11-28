use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{NEW_EXPR, PLUS, PREFIX_EXPR};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `new Date().getTime()`, `new Date().valueOf()` and `+new Date()` create a date object
/// only to read the current time as a number, which `Date.now()` returns directly.
///
/// The `new Date` must have no arguments and refer to the global `Date`. The fix, which is
/// safe, writes `Date.now()`.
pub(crate) struct DateForTimestamp(RuleInfo);

impl DateForTimestamp {
    pub(crate) fn new() -> Self {
        Self(info(
            "date-for-timestamp",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `Date` object is created only to read the current time as a number",
        ))
    }
}

impl Default for DateForTimestamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DateForTimestamp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR, PREFIX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let is_now = |node: SyntaxNode<'_>| {
            let node = unparen(node);
            node.kind() == NEW_EXPR
                && calls::args(node).is_empty()
                && calls::callee(node).is_some_and(|c| scopes.global(c) == Some("Date"))
        };
        let mut found = Vec::new();
        for call in calls::named(cx, &["getTime", "valueOf"]) {
            if calls::args(call).is_empty() && calls::receiver(call).is_some_and(is_now) {
                found.push(call);
            }
        }
        for prefix in cx.nodes_of(PREFIX_EXPR) {
            if prefix.first_token().is_some_and(|t| t.kind() == PLUS)
                && prefix.first_child().is_some_and(is_now)
            {
                found.push(prefix);
            }
        }
        found.sort_by_key(|n| n.id().0);
        for node in found {
            cx.report(node, "this reads the current time through a new `Date`; `Date.now()` returns it")
                .fix(Applicability::Safe, "write `Date.now()`", vec![replace(node, "Date.now()")])
                .emit();
        }
    }
}
