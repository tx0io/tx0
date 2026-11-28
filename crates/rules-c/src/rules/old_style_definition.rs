use tx0_c::kind::{DECLARATION, FUNCTION_DEF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, info};
use crate::syntax::recovered;

/// `int add(a, b) int a, b; { ... }`: definitions of this kind do not give the function a
/// prototype, so calls are not checked against the parameters, and C23 removed them.
pub(crate) struct OldStyleDefinition(RuleInfo);

impl OldStyleDefinition {
    pub(crate) fn new() -> Self {
        Self(info(
            "old-style-definition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function is defined in the old style, with the types of its parameters declared after the parentheses",
        ))
    }
}

impl Default for OldStyleDefinition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OldStyleDefinition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !def.children().any(|c| c.kind() == DECLARATION) || recovered(def) {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` is defined in the old style without a prototype"))
                .note("declare the parameter types inside the parentheses")
                .emit();
        }
    }
}
