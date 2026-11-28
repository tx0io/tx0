use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, FUNCTION_DECL, NAME};

use super::info;

/// Function declarations in blocks behave differently in strict and sloppy mode and
/// differed between engines for years: in sloppy mode the function also leaks into the
/// enclosing function. A function expression assigned to a `const` is scoped to the block
/// in every mode.
///
/// Reported are function declarations whose parent is a block that is not the body of a
/// function.
pub(crate) struct BlockScopedFunctionDeclaration(RuleInfo);

impl BlockScopedFunctionDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "block-scoped-function-declaration",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function is declared inside a block such as an `if` or loop body",
        ))
    }
}

impl Default for BlockScopedFunctionDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockScopedFunctionDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in cx.nodes_of(FUNCTION_DECL) {
            let Some(block) = function.parent().filter(|p| p.kind() == BLOCK) else { continue };
            if block.parent().is_some_and(|p| {
                crate::syntax::FUNCTIONS.contains(&p.kind()) || p.kind() == tx0_ts::kind::STATIC_BLOCK
            }) {
                continue;
            }
            let target = function.child(NAME).unwrap_or(function);
            cx.report(target, "this function is declared in a block, where its scope depends on the mode")
                .emit();
        }
    }
}
