use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The Kotlin coding conventions name functions in lower camel case, such as `loadUser`. Left
/// alone are names in backquotes, as tests use, factory functions named after the type they
/// return, and functions with annotations, such as composable functions, whose conventions
/// differ.
pub(crate) struct FunctionNaming(RuleInfo);

impl FunctionNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function name starts with an uppercase letter or has underscores",
        ))
    }
}

impl Default for FunctionNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            let Some(name) = decl.child(NAME) else { continue };
            let name_text = text(name);
            if name_text.starts_with('`') || !annotations(decl).is_empty() || has_modifier(decl, OVERRIDE_KW)
            {
                continue;
            }
            let lower = name_text.starts_with(|c: char| c.is_lowercase());
            if lower && !name_text.trim_start_matches('_').contains('_') {
                continue;
            }
            if !lower && return_type(decl).and_then(type_name) == Some(name_text) {
                continue;
            }
            cx.report(name, format!("`{name_text}` is not in lower camel case")).emit();
        }
    }
}
