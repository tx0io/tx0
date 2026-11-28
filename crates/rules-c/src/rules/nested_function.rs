use tx0_c::kind::FUNCTION_DEF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A function defined in the body of another is a GNU extension that other compilers
/// reject; taking its address needs an executable stack on many systems.
pub(crate) struct NestedFunction(RuleInfo);

impl NestedFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-function",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function is defined inside another function, an extension of GNU C",
        ))
    }
}

impl Default for NestedFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(FUNCTION_DEF).filter(|f| f.ancestors().any(|a| a.kind() == FUNCTION_DEF)).collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            cx.report(node, format!("`{name}` is defined inside another function")).emit();
        }
    }
}
