use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    ARROW_FUNCTION, FUNCTION_DECL, FUNCTION_EXPR, JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT,
};

use super::{info, react};
use crate::jsx::tag_name;

/// A component declared in the body of another is a new function on every render. React
/// sees a different component type each time, unmounts the old one with all its state and
/// mounts the new one, and inputs inside it lose focus. Components belong at the top level
/// of the module.
///
/// Reported are functions with a capitalized name that are declared inside a component and
/// used as a JSX tag in it.
pub(crate) struct ComponentDefinedInRender(RuleInfo);

impl ComponentDefinedInRender {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-defined-in-render",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a component is defined inside another component and rendered there, so it is new on every render",
        ))
    }
}

impl Default for ComponentDefinedInRender {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentDefinedInRender {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !react::uses_react(cx) {
            return;
        }
        let inner: Vec<_> = cx
            .nodes_of(FUNCTION_DECL)
            .chain(cx.nodes_of(ARROW_FUNCTION))
            .chain(cx.nodes_of(FUNCTION_EXPR))
            .collect();
        for function in inner {
            if !react::is_component(function) || !react::returns_jsx(function) {
                continue;
            }
            let Some(outer) = function.ancestors().find(|a| react::is_plain_function(*a)) else { continue };
            if !react::is_component(outer) || !react::returns_jsx(outer) {
                continue;
            }
            let Some(name) = react::function_name(function) else { continue };
            let used = outer.descendants().any(|n| {
                (n.kind() == JSX_OPENING_ELEMENT || n.kind() == JSX_SELF_CLOSING_ELEMENT)
                    && n.parent()
                        .map(|e| if n.kind() == JSX_OPENING_ELEMENT { e } else { n })
                        .and_then(tag_name)
                        .as_deref()
                        == Some(name.as_str())
            });
            if used {
                cx.report(
                    function,
                    format!("`{name}` is a new component on every render of the one around it"),
                )
                .emit();
            }
        }
    }
}
