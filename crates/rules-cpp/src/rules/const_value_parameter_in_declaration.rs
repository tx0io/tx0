use tx0_cpp::kind::{CONST_KW, DECLARATION, INIT_DECLARATOR, NAME};

use crate::cxx::{function_declarator, has_keyword, params};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Top-level `const` on a parameter taken by value is not part of the function's type; in a
/// declaration it only adds noise, and the definition may differ. It belongs, if anywhere, on
/// the definition.
pub(crate) struct ConstValueParameterInDeclaration(RuleInfo);

impl ConstValueParameterInDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "const-value-parameter-in-declaration",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a function declaration that is not a definition marks a by-value parameter `const`, which means nothing to callers",
        ))
    }
}

impl Default for ConstValueParameterInDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstValueParameterInDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("const") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if declaration.child(INIT_DECLARATOR).is_none() {
                continue;
            }
            let Some(declarator) = function_declarator(declaration) else { continue };
            for param in params(declarator) {
                let specifiers = param.child(tx0_cpp::kind::SPECIFIERS);
                let value = param
                    .children()
                    .filter(|c| c.kind() != tx0_cpp::kind::SPECIFIERS)
                    .all(|c| c.kind() == NAME);
                if !has_keyword(specifiers, CONST_KW)
                    || !value
                    || param.child_token(tx0_cpp::kind::EQ).is_some()
                {
                    continue;
                }
                cx.report(param, "`const` on a parameter taken by value has no meaning in a declaration")
                    .note("leave `const` out of the declaration")
                    .emit();
            }
        }
    }
}
