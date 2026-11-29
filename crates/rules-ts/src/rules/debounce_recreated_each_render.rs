use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, DECLARATOR, VAR_DECL};

use super::{info, react};

/// A debounced function waits for calls to stop before it runs, which only works while the
/// same function receives all the calls. Created in the body of a component, it is new on
/// every render, so each render starts its own timer and the calls are not combined.
/// `useMemo`, `useCallback` or `useRef` keeps one function.
///
/// Reported are calls of `debounce` and `throttle`, alone or as members of `_` or
/// `lodash`, that initialize a variable directly in the body of a component or hook.
pub(crate) struct DebounceRecreatedEachRender(RuleInfo);

impl DebounceRecreatedEachRender {
    pub(crate) fn new() -> Self {
        Self(info(
            "debounce-recreated-each-render",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a component creates a debounced or throttled function on every render, so the delay never takes effect",
        ))
    }
}

impl Default for DebounceRecreatedEachRender {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DebounceRecreatedEachRender {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("debounce") && !text.contains("throttle") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(
                target.text(),
                b"debounce"
                    | b"throttle"
                    | b"_.debounce"
                    | b"_.throttle"
                    | b"lodash.debounce"
                    | b"lodash.throttle"
            ) {
                continue;
            }
            let Some(declarator) = call.parent().filter(|p| p.kind() == DECLARATOR) else { continue };
            let Some(statement) = declarator.parent().filter(|p| p.kind() == VAR_DECL) else { continue };
            let Some(function) = statement.parent().and_then(tx0_syntax::SyntaxNode::parent) else {
                continue;
            };
            if statement.parent().is_some_and(|b| b.kind() == tx0_ts::kind::BLOCK)
                && react::is_component_or_hook(function)
            {
                cx.report(
                    call,
                    "this creates a new debounced function on every render, so calls are never combined",
                )
                .emit();
            }
        }
    }
}
