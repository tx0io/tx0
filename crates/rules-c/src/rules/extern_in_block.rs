use tx0_c::kind::{COMPOUND_STMT, DECLARATION, EXTERN_KW, INIT_DECLARATOR, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::declares_function;

/// `extern int verbose;` inside a function: the type is repeated away from the
/// definition and the header, so a change to the definition leaves this copy behind,
/// with undefined behaviour if the types no longer match.
pub(crate) struct ExternInBlock(RuleInfo);

impl ExternInBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "extern-in-block",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a variable is declared `extern` inside a block",
        ))
    }
}

impl Default for ExternInBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExternInBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == COMPOUND_STMT))
            .filter(|d| d.child(SPECIFIERS).is_some_and(|s| s.child_token(EXTERN_KW).is_some()))
            .collect();
        for declaration in found {
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                if declares_function(declarator) {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let shown = crate::facts::name_of(name);
                cx.report(declarator, format!("`{shown}` is declared `extern` inside a block")).emit();
            }
        }
    }
}
