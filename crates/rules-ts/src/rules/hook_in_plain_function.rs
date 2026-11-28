use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, CONSTRUCTOR, FUNCTION_DECL, METHOD};

use super::{info, react};

/// Hooks keep their state in the component being rendered, so React only allows calling
/// them from components and from other hooks. Called from a plain function or a class
/// method, they throw or attach state to whichever component happens to call that
/// function.
///
/// Reported are calls of the hooks of React, such as `useState` and `useEffect`, whose
/// innermost enclosing function is a function declaration with a name that starts with
/// neither a capital letter nor `use`, or a class method not named like a hook, in files
/// that import React.
pub(crate) struct HookInPlainFunction(RuleInfo);

impl HookInPlainFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "hook-in-plain-function",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a React hook is called in a function that is neither a component nor a hook",
        ))
    }
}

impl Default for HookInPlainFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HookInPlainFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("from \"react\"") && !cx.text().contains("from 'react'") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = react::hook(call).filter(|n| react::BUILT_IN_HOOKS.contains(&n.as_str())) else {
                continue;
            };
            let Some(function) = react::enclosing_function(call) else { continue };
            let plain = match function.kind() {
                k if k == METHOD || k == CONSTRUCTOR => {
                    function.parent().is_some_and(|p| p.kind() == tx0_ts::kind::CLASS_BODY)
                        && !crate::syntax::member_name_token(function).is_some_and(|t| {
                            let name = crate::syntax::token_str(t);
                            name == "use" || react::hook_name(name)
                        })
                }
                k if k == FUNCTION_DECL => react::function_name(function).is_some_and(|n| {
                    !n.starts_with(|c: char| c.is_ascii_uppercase()) && !react::hook_name(&n)
                }),
                _ => false,
            };
            if plain && !crate::syntax::recovered(call) {
                cx.report(call, format!("`{name}` is called outside a component or hook")).emit();
            }
        }
    }
}
