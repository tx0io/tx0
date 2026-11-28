use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, EXPR_STMT, NAME_REF};

use super::{info, react};
use crate::syntax::{callee, unparen};

/// Calling the setter of a `useState` in the body of the component that owns it schedules
/// another render, which calls the setter again. React stops this loop with the error "Too
/// many re-renders". Setting state belongs in an event handler or an effect, or behind a
/// condition that stops it, as when state is derived from props.
///
/// Reported are calls of a state setter that are statements directly in the body of the
/// component or hook that declared the state, outside any condition, loop or nested
/// function.
pub(crate) struct StateSetDuringRender(RuleInfo);

impl StateSetDuringRender {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-set-during-render",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a component sets its own state unconditionally while it renders, which renders it again without end",
        ))
    }
}

impl Default for StateSetDuringRender {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StateSetDuringRender {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for state in react::states(cx) {
            let Some(body) = state.owner.child(BLOCK) else { continue };
            let setter = state.setter.text();
            for statement in body.children().filter(|s| s.kind() == EXPR_STMT) {
                let Some(call) =
                    statement.first_child().map(unparen).filter(|c| c.kind() == tx0_ts::kind::CALL_EXPR)
                else {
                    continue;
                };
                let Some(target) = callee(call).filter(|c| c.kind() == NAME_REF) else { continue };
                if target.text() == setter && call.text_range().start > state.call.text_range().end {
                    cx.report(call, "this state is set on every render, which starts another render").emit();
                }
            }
        }
    }
}
