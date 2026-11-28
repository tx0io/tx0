use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, THIS_EXPR};

use super::{info, react};

/// React calls function components as plain functions, so `this` inside them is
/// `undefined` and `this.props` or `this.state` throws. Props are the first parameter, and
/// state comes from hooks.
///
/// Reported are uses of `this` in a function whose name starts with a capital letter and
/// that returns JSX, outside nested functions with their own `this`.
pub(crate) struct ComponentFunctionReadsThis(RuleInfo);

impl ComponentFunctionReadsThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-function-reads-this",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function component uses `this`, which is `undefined` in it",
        ))
    }
}

impl Default for ComponentFunctionReadsThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentFunctionReadsThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("this") {
            return;
        }
        for this in cx.nodes_of(THIS_EXPR) {
            let Some(function) = this
                .ancestors()
                .find(|a| crate::syntax::FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FUNCTION)
            else {
                continue;
            };
            if function.kind() == ARROW_FUNCTION
                || !react::is_component(function)
                || !react::returns_jsx(function)
            {
                continue;
            }
            let reported = this
                .ancestors()
                .take_while(|a| *a != function)
                .any(|a| crate::syntax::FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FUNCTION);
            if !reported {
                cx.report(this, "`this` is `undefined` in a function component").emit();
            }
        }
    }
}
