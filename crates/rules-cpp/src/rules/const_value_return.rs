use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    CONST_KW, DECLARATION, FUNCTION_DECLARATOR, FUNCTION_DEF, INIT_DECLARATOR, TYPEDEF_NAME,
};
use tx0_rule::{Context, Rule};

use super::info;

/// `const std::string name();` returns a `const` object, so `auto s = name();` and assignments
/// from it copy instead of moving. Returning by plain value has the same safety for the caller
/// and allows the move.
pub(crate) struct ConstValueReturn(RuleInfo);

impl ConstValueReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "const-value-return",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a function returns a class object by `const` value, which stops the caller from moving from it",
        ))
    }
}

impl Default for ConstValueReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstValueReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FUNCTION_DEF, DECLARATION] {
            for node in cx.nodes_of(kind) {
                let Some(specifiers) = node.child(tx0_cpp::kind::SPECIFIERS) else { continue };
                let Some(constant) = specifiers.child_token(CONST_KW) else { continue };
                if specifiers.child(TYPEDEF_NAME).is_none() {
                    continue;
                }
                let holder = if kind == FUNCTION_DEF { Some(node) } else { node.child(INIT_DECLARATOR) };
                let returns_value =
                    holder.is_some_and(|h| h.children().any(|c| c.kind() == FUNCTION_DECLARATOR));
                if !returns_value {
                    continue;
                }
                cx.report(
                    constant.parent(),
                    "the result is returned by `const` value, which cannot be moved from",
                )
                .note("return by plain value")
                .emit();
            }
        }
    }
}
