use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Local `val` and `var` names are in lower camel case by the Kotlin coding conventions.
pub(crate) struct LocalVariableNaming(RuleInfo);

impl LocalVariableNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-variable-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of a local `val` or `var` starts in upper case or contains underscores",
        ))
    }
}

impl Default for LocalVariableNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalVariableNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if !is_local(decl) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            if super::parameter_naming::lower_camel(text(name)) {
                continue;
            }
            cx.report(name, format!("the variable `{}` is not in lower camel case", text(name))).emit();
        }
    }
}
