use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CALL_EXPR, EXPR_STMT, NAME_REF};

use super::{info, react};
use crate::syntax::{arguments, callee, unparen};

/// An effect without a dependency array runs after every render. If it sets state
/// unconditionally, the update causes a render, which runs the effect again, in an endless
/// loop. A dependency array says when the effect has to run.
///
/// Reported are calls of `useEffect` or `useLayoutEffect` with a single argument whose
/// callback calls a state setter of the same component as a statement directly in its
/// body.
pub(crate) struct EffectWithoutDependenciesSetsState(RuleInfo);

impl EffectWithoutDependenciesSetsState {
    pub(crate) fn new() -> Self {
        Self(info(
            "effect-without-dependencies-sets-state",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an effect without a dependency list sets state, which runs it again after every render without end",
        ))
    }
}

impl Default for EffectWithoutDependenciesSetsState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EffectWithoutDependenciesSetsState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let states = react::states(cx);
        if states.is_empty() {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(react::hook(call).as_deref(), Some("useEffect" | "useLayoutEffect")) {
                continue;
            }
            let args = arguments(call);
            let [callback] = args.as_slice() else { continue };
            let Some(owner) = react::enclosing_function(call) else { continue };
            let Some(body) = unparen(*callback).child(BLOCK) else { continue };
            for statement in body.children().filter(|s| s.kind() == EXPR_STMT) {
                let Some(inner) = statement.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR)
                else {
                    continue;
                };
                let Some(target) = callee(inner).filter(|c| c.kind() == NAME_REF) else { continue };
                if states.iter().any(|s| s.owner == owner && s.setter.text() == target.text()) {
                    cx.report(
                        inner,
                        "this effect has no dependency list and sets state, so it runs after every render",
                    )
                    .emit();
                }
            }
        }
    }
}
