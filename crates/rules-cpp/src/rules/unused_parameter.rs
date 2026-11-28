use tx0_cpp::kind::{ATTRIBUTE_SPEC, FUNCTION_DEF, IDENT, MACRO_ARG, MACRO_STMT, NAME, PARAM};

use crate::cxx::{body, function_declarator, params};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A parameter that the body ignores is either left over from a change or required by an
/// interface; in the second case leaving out its name, or `[[maybe_unused]]`, says so. Bodies
/// with macros, which may use the name, are left alone.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a named parameter of a function definition is never used in its body",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = function_declarator(def) else { continue };
            let Some(block) = body(def) else { continue };
            if block.descendants().any(|d| {
                d.kind() == MACRO_ARG || d.kind() == MACRO_STMT || d.kind() == tx0_syntax::SyntaxKind::ERROR
            }) {
                continue;
            }
            for param in params(declarator) {
                if param.child(ATTRIBUTE_SPEC).is_some() || param.kind() != PARAM {
                    continue;
                }
                let Some(name) = param.children().find_map(|c| {
                    crate::syntax::declarator_name(c).filter(|_| c.kind() != tx0_cpp::kind::SPECIFIERS)
                }) else {
                    continue;
                };
                let used = block.tokens().any(|t| t.kind() == IDENT && t.text() == name.text())
                    || def
                        .child(tx0_cpp::kind::CTOR_INITIALIZER)
                        .is_some_and(|i| i.tokens().any(|t| t.text() == name.text()));
                if used {
                    continue;
                }
                let _ = NAME;
                let written = String::from_utf8_lossy(name.text());
                cx.report(param, format!("the parameter `{written}` is not used"))
                    .note("remove it, or leave out its name if an interface requires it")
                    .emit();
            }
        }
    }
}
