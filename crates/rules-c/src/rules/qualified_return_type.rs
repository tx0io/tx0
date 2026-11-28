use tx0_c::kind::{CONST_KW, DECLARATION, FUNCTION_DEF, SPECIFIERS, VOLATILE_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::types::{Derived, derivations};

/// `const int width(void)`: a returned value is not an object, so `const` or `volatile`
/// on its type is dropped; it was likely meant for what a returned pointer points to.
pub(crate) struct QualifiedReturnType(RuleInfo);

impl QualifiedReturnType {
    pub(crate) fn new() -> Self {
        Self(info(
            "qualified-return-type",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function returns a value of a `const` or `volatile` type, a qualifier that has no effect on a returned value",
        ))
    }
}

impl Default for QualifiedReturnType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QualifiedReturnType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> = Vec::new();
        for kind in [FUNCTION_DEF, DECLARATION] {
            for node in cx.nodes_of(kind) {
                let Some(specifiers) = node.child(SPECIFIERS) else { continue };
                if !specifiers.child_tokens().any(|t| t.kind() == CONST_KW || t.kind() == VOLATILE_KW) {
                    continue;
                }
                let declarators: Vec<SyntaxNode<'_>> = if kind == FUNCTION_DEF {
                    node.children().filter(|c| crate::syntax::DECLARATORS.contains(&c.kind())).collect()
                } else {
                    node.children()
                        .filter(|c| c.kind() == tx0_c::kind::INIT_DECLARATOR)
                        .filter_map(tx0_syntax::SyntaxNode::first_child)
                        .collect()
                };
                for declarator in declarators {
                    if derivations(declarator).is_some_and(|d| d == [Derived::Function])
                        && plain_parameters(declarator)
                    {
                        found.push((specifiers, declarator));
                    }
                }
            }
        }
        found.sort_by_key(|(s, _)| s.text_range().start);
        for (specifiers, declarator) in found {
            if specifiers.text().starts_with(b"typedef") || cx.text_of(specifiers).contains("typedef") {
                continue;
            }
            let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
            let shown = crate::facts::name_of(name);
            cx.report(specifiers, format!("the qualifier on the return type of `{shown}` has no effect"))
                .emit();
        }
    }
}

/// Whether a function declarator's parameters are declarations, `(void)` or none, as
/// opposed to the arguments of a macro that declares something, as `DECLARE_TABLE(name,
/// 4)` reads; a name in capitals is taken for a macro too.
fn plain_parameters(declarator: SyntaxNode<'_>) -> bool {
    let Some(name) = crate::syntax::declarator_name(declarator) else { return false };
    if !name.text().iter().any(u8::is_ascii_lowercase) {
        return false;
    }
    let Some(params) = crate::types::definition_params(declarator) else { return false };
    params.children().all(|p| p.kind() == tx0_c::kind::PARAM && p.child(SPECIFIERS).is_some())
}
