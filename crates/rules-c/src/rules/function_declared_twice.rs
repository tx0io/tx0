use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::same_tokens;
use crate::types::declares_function;

/// The same prototype written twice in a file adds nothing, and when one copy is changed
/// the other keeps declaring the old signature.
pub(crate) struct FunctionDeclaredTwice(RuleInfo);

impl FunctionDeclaredTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-declared-twice",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function is declared twice at file scope with the same text",
        ))
    }
}

impl Default for FunctionDeclaredTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionDeclaredTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let declarations: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
            .filter(|d| {
                let inits: Vec<_> = d.children().filter(|c| c.kind() == INIT_DECLARATOR).collect();
                inits.len() == 1 && inits[0].first_child().is_some_and(declares_function)
            })
            .collect();
        if declarations.len() < 2 {
            return;
        }
        let scopes = crate::scope::Scopes::of(cx);
        for (i, later) in declarations.iter().enumerate() {
            if scopes.regions().in_alternative(later.text_range().start) {
                continue;
            }
            let name = declared_name(*later);
            let Some(earlier) =
                declarations[..i].iter().find(|d| declared_name(**d) == name && same_tokens(**d, *later))
            else {
                continue;
            };
            if scopes.regions().in_alternative(earlier.text_range().start) {
                continue;
            }
            cx.report(*later, "this function is already declared with the same text")
                .label(*earlier, "declared here")
                .emit();
        }
    }
}

/// The name a declaration of one function declares.
fn declared_name(declaration: tx0_syntax::SyntaxNode<'_>) -> Option<&[u8]> {
    let declarator = declaration.children().find(|c| c.kind() == INIT_DECLARATOR)?.first_child()?;
    crate::syntax::declarator_name(declarator).map(tx0_syntax::SyntaxToken::text)
}
