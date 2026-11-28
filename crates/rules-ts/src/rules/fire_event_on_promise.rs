use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};
use crate::syntax::{arguments, callee, unparen};

/// `findBy` queries return a promise of the element. Passed to `fireEvent` without
/// `await`, the event is dispatched to the promise object, which throws or does nothing.
///
/// Reported are `fireEvent` calls whose argument is a `findBy` or `findAllBy` call.
pub(crate) struct FireEventOnPromise(RuleInfo);

impl FireEventOnPromise {
    pub(crate) fn new() -> Self {
        Self(info(
            "fire-event-on-promise",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`fireEvent` is given the promise of a `findBy` query instead of the element",
        ))
    }
}

impl Default for FireEventOnPromise {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FireEventOnPromise {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library/") {
            return;
        }
        if !cx.text().contains("fireEvent") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !callee(call).is_some_and(|c| c.text().starts_with(b"fireEvent")) {
                continue;
            }
            for arg in arguments(call) {
                let arg = unparen(arg);
                if arg.kind() == CALL_EXPR && testing::query(arg).is_some_and(|q| q.starts_with("find")) {
                    cx.report(arg, "this is a promise of the element, not the element").emit();
                }
            }
        }
    }
}
