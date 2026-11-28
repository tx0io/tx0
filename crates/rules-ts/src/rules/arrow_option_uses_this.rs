use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, OBJECT_EXPR, THIS_EXPR};

use super::{info, vue};

/// Vue calls methods, computed properties, watchers and hooks with the component as
/// `this`. An arrow function takes `this` from where it was written, the module, so
/// `this.count` inside it is undefined.
///
/// Reported are arrow functions that use `this` and are a member of the `methods`,
/// `computed` or `watch` options, or are the `data` option or a lifecycle hook.
pub(crate) struct ArrowOptionUsesThis(RuleInfo);

impl ArrowOptionUsesThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "arrow-option-uses-this",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue option is an arrow function that uses `this`, which is not the component there",
        ))
    }
}

impl Default for ArrowOptionUsesThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrowOptionUsesThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let mut functions = Vec::new();
            for group in ["methods", "computed", "watch"] {
                if let Some(object) =
                    vue::member(options, group).and_then(vue::value).filter(|o| o.kind() == OBJECT_EXPR)
                {
                    functions.extend(vue::members(object).into_iter().filter_map(|(_, m)| vue::value(m)));
                }
            }
            for hook in [
                "data",
                "created",
                "mounted",
                "beforeMount",
                "beforeUpdate",
                "updated",
                "beforeUnmount",
                "unmounted",
                "beforeDestroy",
                "destroyed",
                "activated",
                "deactivated",
            ] {
                functions.extend(vue::member(options, hook).and_then(vue::value));
            }
            for function in functions.into_iter().filter(|f| f.kind() == ARROW_FUNCTION) {
                let uses_this = function.descendants().any(|n| {
                    n.kind() == THIS_EXPR
                        && !n.ancestors().take_while(|a| *a != function).any(|a| {
                            crate::syntax::FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FUNCTION
                        })
                });
                if uses_this {
                    cx.report(function, "this arrow function uses `this`, which is not the component").emit();
                }
            }
        }
    }
}
