use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::{info, react};
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, callee, unparen};

/// `setCount(count)` sets the state to the value it has in this render. React skips the
/// update, so the call has no effect; usually a computation of the new value was left out.
///
/// Reported are calls of a `useState` setter whose only argument is the state variable of
/// the same pair.
pub(crate) struct StateSetToItself(RuleInfo);

impl StateSetToItself {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-set-to-itself",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a state setter is called with the current value of its own state, which changes nothing",
        ))
    }
}

impl Default for StateSetToItself {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StateSetToItself {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let states = react::states(cx);
        if states.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call).filter(|c| c.kind() == NAME_REF) else { continue };
            let args = arguments(call);
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            if arg.kind() != NAME_REF {
                continue;
            }
            let (Target::Variable(setter), Target::Variable(value)) =
                (scopes.resolve(target), scopes.resolve(arg))
            else {
                continue;
            };
            let pair = states.iter().any(|s| {
                s.value.is_some_and(|v| scopes.resolve(v) == Target::Variable(value))
                    && scopes.resolve(s.setter) == Target::Variable(setter)
            });
            if pair {
                cx.report(call, "this sets the state to the value it already has").emit();
            }
        }
    }
}
