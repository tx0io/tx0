use tx0_c::kind::{ARG_LIST, COMPOUND_STMT, DEFINE_DIRECTIVE, IDENT, TOKEN_TREE, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::{Define, Directives};

/// `CHECK(a,\n#ifdef DEBUG\n b\n#endif\n)`: lines that would be directives inside the
/// arguments of a function-like macro have undefined behaviour; some preprocessors obey
/// them and others pass them on as text.
///
/// The macro must be defined with parameters in the same file.
pub(crate) struct DirectiveInMacroArguments(RuleInfo);

impl DirectiveInMacroArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "directive-in-macro-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a preprocessor directive stands inside the arguments of a function-like macro, which is undefined",
        ))
    }
}

impl Default for DirectiveInMacroArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DirectiveInMacroArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut macros: Vec<&[u8]> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter_map(Define::of)
            .filter(|d| d.params.is_some())
            .map(|d| d.name.text())
            .collect();
        if macros.is_empty() {
            return;
        }
        macros.sort_unstable();
        let directives = Directives::of(cx);
        let tree = cx.tree();
        for id in &directives.all {
            let directive = tree.node(*id);
            let mut inside = None;
            for ancestor in directive.ancestors() {
                let kind = ancestor.kind();
                if kind == COMPOUND_STMT || kind == TRANSLATION_UNIT {
                    break;
                }
                if kind == ARG_LIST || kind == TOKEN_TREE {
                    let callee = ancestor
                        .parent()
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .filter(|t| t.kind() == IDENT);
                    if let Some(callee) = callee.filter(|c| macros.binary_search(&c.text()).is_ok()) {
                        inside = Some(callee);
                        break;
                    }
                }
            }
            let Some(callee) = inside else { continue };
            let name = String::from_utf8_lossy(callee.text()).into_owned();
            cx.report(directive, format!("this directive is inside the arguments of the macro `{name}`"))
                .note("the standard leaves directives in macro arguments undefined; move the condition outside the call")
                .emit();
        }
    }
}
