use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info_with;
use crate::syntax::*;

/// Many parameters are hard to pass in the right order and suggest that some belong together in
/// a type. Overrides are left alone, as their signature is given, and so are the constructors
/// of data classes, whose parameters are their properties. The maximum is the parameter `max`,
/// 7 by default.
pub(crate) struct ParameterCount(RuleInfo);

impl ParameterCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "parameter-count-limit",
            Tier::Strict,
            &["maintainability"],
            "a function or constructor has more parameters than the configured maximum",
            &[("max", 7, "the most parameters a function or constructor may have")],
        ))
    }
}

impl Default for ParameterCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for decl in cx.nodes_of(FUN_DECL) {
            let count = params(decl).len();
            if count <= max || has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("`{}` has {count} parameters, more than {max}", text(name)))
                .note("group related parameters in a type")
                .emit();
        }
        for decl in cx.nodes_of(CLASS_DECL) {
            let count = params(decl).len();
            if count <= max || has_modifier(decl, DATA_KW) || has_modifier(decl, ANNOTATION_KW) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(
                name,
                format!("the constructor of `{}` has {count} parameters, more than {max}", text(name)),
            )
            .note("group related parameters in a type")
            .emit();
        }
    }
}
