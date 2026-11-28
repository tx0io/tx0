use tx0_c::kind::{COMPOUND_STMT, DECLARATION, INIT_DECLARATOR, SPECIFIERS, TYPEDEF_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::declares_function;

/// `int helper(int);` inside a function body: the declaration is visible only in that
/// block, and when the function's definition changes, the compiler checks the calls
/// against this copy, which nobody updates.
pub(crate) struct FunctionDeclaredInBlock(RuleInfo);

impl FunctionDeclaredInBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-declared-in-block",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function is declared inside a block rather than at file scope",
        ))
    }
}

impl Default for FunctionDeclaredInBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionDeclaredInBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == COMPOUND_STMT))
            .filter(|d| d.child(SPECIFIERS).is_none_or(|s| s.child_token(TYPEDEF_KW).is_none()))
            .collect();
        for declaration in found {
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                if !declares_function(declarator) {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let shown = crate::facts::name_of(name);
                cx.report(declarator, format!("`{shown}` is declared inside a block")).emit();
            }
        }
    }
}
