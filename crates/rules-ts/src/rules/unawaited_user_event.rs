use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{callee, member, unparen};

/// The sessions created with `userEvent.setup()` return promises from `click`, `type` and
/// their siblings. Without `await`, the test goes on before the events are dispatched and
/// its assertions see the old state.
///
/// Reported are statements that call a method of a variable initialized with
/// `userEvent.setup()`, without `await` or `return`.
pub(crate) struct UnawaitedUserEvent(RuleInfo);

impl UnawaitedUserEvent {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-user-event",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method of a user event session is called without `await`",
        ))
    }
}

impl Default for UnawaitedUserEvent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedUserEvent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("userEvent.setup") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !crate::syntax::discarded(call) {
                continue;
            }
            let Some((object, method)) = callee(call).and_then(member) else { continue };
            if object.kind() != NAME_REF || method == "setup" {
                continue;
            }
            let Target::Variable(var) = scopes.resolve(object) else { continue };
            let session = scopes.bindings(var).any(|b| {
                b.node.first_child().is_some_and(|n| n.kind() == NAME)
                    && b.node.children().last().map(unparen).is_some_and(|v| {
                        v.kind() == CALL_EXPR && callee(v).is_some_and(|c| c.text() == b"userEvent.setup")
                    })
            });
            if session {
                cx.report(call, format!("`{method}` returns a promise that is not awaited")).emit();
            }
        }
    }
}
