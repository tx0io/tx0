use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ABSTRACT_KW, BLOCK, EXPLICIT_INTERFACE, EXTERN_KW, INTERNAL_KW, LOCAL_FUNCTION, METHOD_DECL, NAME,
    OVERRIDE_KW, PARAM, PARAM_LIST, PROTECTED_KW, PUBLIC_KW, VIRTUAL_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, body, has_modifier, has_word_modifier, mentions};
use crate::types::{type_child, type_text};

use super::info;

/// A parameter that the body never reads makes every caller compute and pass a value for
/// nothing, and suggests that the method does something with it. For private methods and
/// local functions the parameter can simply be removed. Methods with an empty body, handler
/// shapes with an `EventArgs` parameter, and discards named `_` are left alone.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter of a private method or local function is never used",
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
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            let skip =
                [PUBLIC_KW, PROTECTED_KW, INTERNAL_KW, OVERRIDE_KW, VIRTUAL_KW, ABSTRACT_KW, EXTERN_KW]
                    .iter()
                    .any(|k| has_modifier(decl, *k))
                    || decl.child(EXPLICIT_INTERFACE).is_some()
                    || !attributes(decl).is_empty()
                    || has_word_modifier(decl, "partial");
            if skip {
                continue;
            }
            let Some(code) = body(decl) else { continue };
            if code.kind() == BLOCK && code.children().next().is_none() {
                continue;
            }
            let params: Vec<_> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .collect();
            if params.iter().any(|p| {
                type_child(*p).map(type_text).is_some_and(|t| t.ends_with("EventArgs") || t.ends_with("Args"))
            }) {
                continue;
            }
            for param in params {
                let Some(name) = param.child(NAME) else { continue };
                if name.text().starts_with(b"_") || mentions(code, name.text()) {
                    continue;
                }
                let shown = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(name, format!("the parameter `{shown}` is never used")).emit();
            }
        }
    }
}
