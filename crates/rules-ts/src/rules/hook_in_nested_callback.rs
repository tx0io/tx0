use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARG_LIST, CALL_EXPR};

use super::{info, react};

/// React identifies hooks by the order of their calls during a render. A hook called inside
/// a callback runs when the callback runs, if at all: during an effect, an event, or once
/// per array element, so the order changes and React mixes up the state of hooks.
///
/// Reported are calls of `use...` hooks inside an arrow function or function expression
/// that is passed as an argument, inside a component or hook.
pub(crate) struct HookInNestedCallback(RuleInfo);

impl HookInNestedCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "hook-in-nested-callback",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a React hook is called inside a callback, such as that of an effect or an array method",
        ))
    }
}

impl Default for HookInNestedCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HookInNestedCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("react") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = react::hook(call) else { continue };
            let Some(function) = react::enclosing_function(call) else { continue };
            if !(function.kind() == tx0_ts::kind::ARROW_FUNCTION
                || function.kind() == tx0_ts::kind::FUNCTION_EXPR)
            {
                continue;
            }
            let argument = function.parent().is_some_and(|p| p.kind() == ARG_LIST);
            let call_of_function = function.parent().and_then(tx0_syntax::SyntaxNode::parent);
            // `memo(function X() {})` and `forwardRef((props, ref) => ...)` wrap components.
            let wrapper = call_of_function
                .and_then(crate::syntax::callee_name)
                .is_some_and(|n| matches!(n, "memo" | "forwardRef" | "observer" | "styled" | "withStyles"));
            let outer = function.ancestors().skip(1).find(|a| react::is_plain_function(*a));
            if argument && !wrapper && outer.is_some_and(react::is_component_or_hook) {
                cx.report(call, format!("`{name}` is called inside a callback, not during the render"))
                    .emit();
            }
        }
    }
}
