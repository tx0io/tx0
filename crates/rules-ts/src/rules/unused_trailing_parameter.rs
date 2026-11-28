use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    BLOCK, CLASS_BODY, EXTENDS_CLAUSE, FUNCTION_DECL, IMPLEMENTS_CLAUSE, METHOD, NAME, PARAM, PARAM_LIST,
};

use super::info;
use crate::scope::{Access, Scopes, Target};

/// A parameter that the function never reads makes callers pass a value for nothing and
/// suggests that the function uses it. Parameters before a used one may be needed for
/// the position of the others, so only the trailing ones are reported.
///
/// Reported are trailing parameters of function declarations and methods that are never
/// referenced, unless their name starts with `_`, the method overrides or implements one,
/// the class has a base class or interfaces, or the function has no body.
pub(crate) struct UnusedTrailingParameter(RuleInfo);

impl UnusedTrailingParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-trailing-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the last parameters of a function are never used in its body",
        ))
    }
}

impl Default for UnusedTrailingParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedTrailingParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut queried = None;
        let functions: Vec<_> = cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD)).collect();
        for function in functions {
            if function.child(BLOCK).is_none()
                || function.child_token(tx0_ts::kind::OVERRIDE_KW).is_some()
                || function.child_token(tx0_ts::kind::ABSTRACT_KW).is_some()
            {
                continue;
            }
            if function.kind() == METHOD {
                let Some(class) = function
                    .parent()
                    .filter(|p| p.kind() == CLASS_BODY)
                    .and_then(tx0_syntax::SyntaxNode::parent)
                else {
                    continue;
                };
                if class.child(EXTENDS_CLAUSE).is_some() || class.child(IMPLEMENTS_CLAUSE).is_some() {
                    continue;
                }
            }
            let Some(list) = function.child(PARAM_LIST) else { continue };
            let params: Vec<_> = list.children().filter(|p| p.kind() == PARAM).collect();
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            for param in params.iter().rev() {
                let Some(name) = param.child(NAME) else { break };
                if name.text().starts_with(b"_")
                    || name.text() == b"this"
                    || param.children().any(|c| c.kind() == tx0_ts::kind::DECORATOR)
                {
                    break;
                }
                let Target::Variable(var) = scopes.resolve(name) else { break };
                if scopes.references(var).any(|r| r.access != Access::Declaration)
                    || queried
                        .get_or_insert_with(|| crate::syntax::type_query_names(cx))
                        .contains(&name.text())
                {
                    break;
                }
                cx.report(
                    *param,
                    format!("the parameter `{}` is never used", String::from_utf8_lossy(name.text())),
                )
                .emit();
            }
        }
    }
}
