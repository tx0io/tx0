use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, is_string_literal, receiver_is};
use crate::scope::Scopes;

/// `Class.forName(name)` with a name computed at run time loads whatever class the value
/// names, and runs its static initializer. If the name can come from outside, an attacker
/// picks the code that runs. A literal name, as for a JDBC driver, is left alone.
pub(crate) struct DynamicClassLoading(RuleInfo);

impl DynamicClassLoading {
    pub(crate) fn new() -> Self {
        Self(info(
            "dynamic-class-loading",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-470"],
            "a class is loaded by a name computed at run time",
        ))
    }
}

impl Default for DynamicClassLoading {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DynamicClassLoading {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = calls_named(cx, &["forName"])
            .into_iter()
            .filter(|(_, call)| {
                receiver_is(&scopes, call, "Class")
                    && call.arguments().next().is_some_and(|a| !is_string_literal(a))
            })
            .map(|(node, _)| node)
            .collect();
        for node in found {
            cx.report(node, "the class to load is chosen at run time")
                .note("checking the name against the classes that are expected keeps others from loading")
                .emit();
        }
    }
}
