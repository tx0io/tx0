use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CONSTRUCTOR_DECL, DELEGATE_DECL, LOCAL_FUNCTION, METHOD_DECL, NAME, PARAM, PARAM_LIST, PARAMS_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{attributes, modifiers, name_text};

/// The compiler fills a `[CallerMemberName]`, `[CallerFilePath]`, `[CallerLineNumber]` or
/// `[CallerArgumentExpression]` parameter only when the call leaves it out. With an ordinary
/// optional parameter after it, a call that passes that parameter by position passes its
/// value to the caller-information parameter instead, and the information is lost or wrong.
/// Caller-information parameters belong at the end of the list.
pub(crate) struct CallerInfoParameterNotLast(RuleInfo);

impl CallerInfoParameterNotLast {
    pub(crate) fn new() -> Self {
        Self(info(
            "caller-info-parameter-not-last",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a caller information parameter is followed by an ordinary parameter, which positional calls fill into it",
        ))
    }
}

impl Default for CallerInfoParameterNotLast {
    fn default() -> Self {
        Self::new()
    }
}

const CALLER_INFO: &[&str] =
    &["CallerMemberName", "CallerFilePath", "CallerLineNumber", "CallerArgumentExpression"];

impl Rule for CallerInfoParameterNotLast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of_kinds(&[METHOD_DECL, CONSTRUCTOR_DECL, LOCAL_FUNCTION, DELEGATE_DECL]) {
            let params: Vec<SyntaxNode<'_>> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .collect();
            let info_at =
                |p: &SyntaxNode<'_>| attributes(*p).iter().any(|a| CALLER_INFO.contains(&a.as_str()));
            let Some(first) = params.iter().position(info_at) else { continue };
            let Some(ordinary) = params[first + 1..]
                .iter()
                .find(|p| !info_at(p) && !modifiers(**p).any(|t| t.kind() == PARAMS_KW))
            else {
                continue;
            };
            let caller = name_text(params[first]);
            cx.report(
                params[first].child(NAME).unwrap_or(params[first]),
                format!("`{caller}` takes caller information but `{}` comes after it", name_text(*ordinary)),
            )
            .label(*ordinary, "a positional argument for this parameter fills the one before")
            .note("move the caller information parameters to the end")
            .emit();
        }
    }
}
