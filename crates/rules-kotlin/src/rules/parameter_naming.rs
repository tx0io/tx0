use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The Kotlin coding conventions name parameters in lower camel case, as `userId`, without
/// underscores; a leading underscore is accepted. Overrides are left out, as their names
/// follow the overridden function.
pub(crate) struct ParameterNaming(RuleInfo);

impl ParameterNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function or constructor parameter is not named in lower camel case",
        ))
    }
}

impl Default for ParameterNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in
            cx.nodes_of(FUN_DECL).chain(cx.nodes_of(CLASS_DECL)).chain(cx.nodes_of(SECONDARY_CONSTRUCTOR))
        {
            if has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            for param in params(decl) {
                let Some(name) = param.child(NAME) else { continue };
                if lower_camel(text(name)) {
                    continue;
                }
                cx.report(name, format!("the parameter `{}` is not in lower camel case", text(name))).emit();
            }
        }
    }
}

/// Whether a name is in lower camel case: after any leading underscores, which mark backing
/// properties and parameters that shadow them, it starts with a lowercase letter and has no
/// underscores. Backquoted names and `_` are accepted as they are.
pub(crate) fn lower_camel(name: &str) -> bool {
    let bare = name.trim_start_matches('_');
    name.starts_with('`')
        || bare.is_empty()
        || bare.starts_with(|c: char| c.is_lowercase()) && !bare.contains('_')
}
