use tx0_c::kind::{COMPOUND_STMT, DECLARATION, FOR_STMT, FUNCTION_DEF, INIT_DECLARATOR, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::{as_written, info};
use crate::syntax::{DECLARATORS, declarator_name};
use crate::types::definition_params;

/// `int i; ... for (...) { int i; ... }`: the inner variable hides the outer one, and code
/// in the inner block that was meant to use the outer one silently uses the new one.
pub(crate) struct ShadowedVariable(RuleInfo);

impl ShadowedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable has the name of a variable or parameter of an enclosing scope in the same function",
        ))
    }
}

impl Default for ShadowedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INIT_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let Some(name) = init.first_child().and_then(declarator_name) else { continue };
            let Some(declaration) = init.parent().filter(|d| d.kind() == DECLARATION) else { continue };
            let Some(own) =
                declaration.parent().filter(|b| b.kind() == COMPOUND_STMT || b.kind() == FOR_STMT)
            else {
                continue;
            };
            let Some(outer) = outer_declaration(own, declaration, name) else { continue };
            if !as_written(&scopes, init) {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(init, format!("`{text}` hides a variable of the same name declared around it"))
                .label(outer, "declared here")
                .emit();
        }
    }
}

use crate::scope::Scopes;

/// A declaration of the same name in a scope around the block, before the block, up to
/// the parameters of the function.
fn outer_declaration<'a>(
    own: SyntaxNode<'a>,
    declaration: SyntaxNode<'a>,
    name: SyntaxToken<'_>,
) -> Option<SyntaxNode<'a>> {
    let mut child = own;
    for ancestor in own.ancestors() {
        if ancestor.kind() == FUNCTION_DEF {
            let declarator = ancestor.children().find(|c| DECLARATORS.contains(&c.kind()))?;
            let params = definition_params(declarator)?;
            return params.children().filter(|p| p.kind() == PARAM).find(|p| {
                p.children()
                    .find(|c| DECLARATORS.contains(&c.kind()))
                    .and_then(declarator_name)
                    .is_some_and(|n| n.text() == name.text())
            });
        }
        if ancestor.kind() == COMPOUND_STMT || ancestor.kind() == FOR_STMT {
            let before = ancestor.children().take_while(|c| *c != child);
            for item in before.filter(|c| c.kind() == DECLARATION) {
                if let Some(found) = item.children().filter(|c| c.kind() == INIT_DECLARATOR).find(|d| {
                    d.first_child().and_then(declarator_name).is_some_and(|n| n.text() == name.text())
                }) && found != declaration
                {
                    return Some(found);
                }
            }
        }
        child = ancestor;
    }
    None
}
