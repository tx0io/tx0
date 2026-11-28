use tx0_c::kind::{INT_KW, PARAM, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int main(char *arg)` or `int main(int argc)`: the standard defines `main` with no
/// parameters or with an `int` count and an array of strings; with other parameters the
/// behaviour depends on the implementation, and the program reads garbage.
pub(crate) struct MainParametersUnusual(RuleInfo);

impl MainParametersUnusual {
    pub(crate) fn new() -> Self {
        Self(info(
            "main-parameters-unusual",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`main` is defined with parameters other than none, `(int, char **)` or `(int, char **, char **)`",
        ))
    }
}

impl Default for MainParametersUnusual {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MainParametersUnusual {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(tx0_c::kind::FUNCTION_DEF).collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            if name != "main" || def.parent().is_none_or(|p| p.kind() != tx0_c::kind::TRANSLATION_UNIT) {
                continue;
            }
            let Some(declarator) = def.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            let Some(params) = crate::types::definition_params(declarator) else { continue };
            let list: Vec<_> = params.children().filter(|c| c.kind() == PARAM).collect();
            let void_only = list.len() == 1 && list[0].text().trim_ascii() == b"void";
            if list.is_empty() || void_only {
                continue;
            }
            let first_int = list[0].child(SPECIFIERS).is_some_and(|s| {
                s.child_tokens().any(|t| t.kind() == INT_KW) && s.children().next().is_none()
            }) && list[0]
                .children()
                .filter(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                .all(|d| d.kind() == tx0_c::kind::NAME);
            let typedefed = list[0].child(SPECIFIERS).is_some_and(|s| s.children().next().is_some());
            if typedefed || (first_int && (list.len() == 2 || list.len() == 3)) {
                continue;
            }
            cx.report(node, "`main` takes parameters that the standard does not define for it").emit();
        }
    }
}
