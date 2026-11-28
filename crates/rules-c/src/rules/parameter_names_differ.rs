use tx0_c::kind::{DECLARATION, FUNCTION_DEF, INIT_DECLARATOR, PARAM, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::types::{declares_function, definition_params};

/// `int copy(char *dst, const char *src);` and later `int copy(char *src, const char
/// *dst) { ... }`: the names that document the parameters disagree, and either the
/// declaration misleads its readers or the arguments were swapped.
///
/// Parameters left unnamed in the declaration are left alone, and so are declarations in
/// branches of conditional directives.
pub(crate) struct ParameterNamesDiffer(RuleInfo);

impl ParameterNamesDiffer {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-names-differ",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function's declaration and definition in the same file give a parameter different names",
        ))
    }
}

impl Default for ParameterNamesDiffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterNamesDiffer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let defs: Vec<_> = cx.nodes_of(FUNCTION_DEF).collect();
        if defs.is_empty() {
            return;
        }
        // The prototypes at file scope, by name.
        let mut prototypes: Vec<(&[u8], SyntaxNode<'_>)> = Vec::new();
        for declaration in
            cx.nodes_of(DECLARATION).filter(|d| d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
        {
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                if !declares_function(declarator) {
                    continue;
                }
                if let (Some(name), Some(params)) =
                    (crate::syntax::declarator_name(declarator), definition_params(declarator))
                {
                    prototypes.push((name.text(), params));
                }
            }
        }
        if prototypes.is_empty() {
            return;
        }
        let regions = crate::scope::Scopes::of(cx);
        for def in defs {
            let Some(declarator) = def.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            let (Some(name), Some(params)) =
                (crate::syntax::declarator_name(declarator), definition_params(declarator))
            else {
                continue;
            };
            for (_, prototype) in prototypes.iter().filter(|(n, _)| *n == name.text()) {
                if regions.regions().in_alternative(prototype.text_range().start)
                    || regions.regions().in_alternative(params.text_range().start)
                {
                    continue;
                }
                let declared = names(*prototype);
                let defined = names(params);
                if declared.len() != defined.len() {
                    continue;
                }
                let differing = declared
                    .iter()
                    .zip(&defined)
                    .find(|(a, b)| matches!((a, b), (Some(x), Some(y)) if x.text() != y.text()));
                let Some((Some(a), Some(b))) = differing else { continue };
                let function = crate::facts::name_of(name);
                let (x, y) = (crate::facts::name_of(*a), crate::facts::name_of(*b));
                cx.report(
                    b.parent(),
                    format!("`{function}` names this parameter `{x}` in its declaration but `{y}` here"),
                )
                .emit();
                break;
            }
        }
    }
}

/// The names of the parameters of a list, `None` for unnamed ones.
fn names(params: SyntaxNode<'_>) -> Vec<Option<tx0_syntax::SyntaxToken<'_>>> {
    params
        .children()
        .filter(|c| c.kind() == PARAM)
        .map(|p| {
            p.children()
                .find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                .and_then(crate::syntax::declarator_name)
        })
        .collect()
}
