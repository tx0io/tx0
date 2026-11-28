use tx0_c::kind::{CONST_KW, DECLARATION, INIT_DECLARATOR, PARAM, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{declares_function, definition_params, derivations};

/// `int area(const int w, const int h);`: `const` on a parameter passed by value only
/// matters inside the function's definition; in a declaration it is noise that callers
/// read as part of the interface.
pub(crate) struct ConstValueParameterInDeclaration(RuleInfo);

impl ConstValueParameterInDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "const-value-parameter-in-declaration",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a parameter passed by value is declared `const` in a prototype, where the qualifier means nothing",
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
        let mut found = Vec::new();
        for declaration in cx.nodes_of(DECLARATION) {
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                if !declares_function(declarator) {
                    continue;
                }
                let Some(params) = definition_params(declarator) else { continue };
                for param in params.children().filter(|c| c.kind() == PARAM) {
                    let Some(specifiers) = param.child(SPECIFIERS) else { continue };
                    if specifiers.child_token(CONST_KW).is_none() {
                        continue;
                    }
                    let by_value =
                        match param.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind())) {
                            Some(d) => derivations(d).is_some_and(|steps| steps.is_empty()),
                            None => false,
                        };
                    if by_value {
                        found.push(param);
                    }
                }
            }
        }
        for param in found {
            cx.report(param, "`const` on a parameter passed by value means nothing in a declaration").emit();
        }
    }
}
