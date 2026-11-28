use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The Kotlin coding conventions name constants in screaming snake case, such as `MAX_RETRIES`.
pub(crate) struct ConstantNaming(RuleInfo);

impl ConstantNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `const val` is not named in upper case with underscores",
        ))
    }
}

impl Default for ConstantNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if !has_modifier(decl, CONST_KW) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            let name_text = text(name);
            if name_text.starts_with('`')
                || name_text.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                continue;
            }
            cx.report(name, format!("the constant `{name_text}` is not in upper case")).emit();
        }
    }
}
