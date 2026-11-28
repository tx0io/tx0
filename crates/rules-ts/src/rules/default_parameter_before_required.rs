use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{DOT3, EQ, NAME, PARAM, PARAM_LIST, QUESTION, THIS_KW};

use super::info;

/// A default value only applies when the argument is left out or `undefined`. On a
/// parameter followed by a required one, callers cannot leave it out without passing
/// `undefined` explicitly, so the default rarely does what it seems to promise.
///
/// A parameter with a default value is reported when a later parameter has neither a
/// default value nor `?`, and is not a rest parameter. Reducers written as `(state =
/// initial, action) => ...` follow this shape on purpose, which is why this is a strict
/// rule.
pub(crate) struct DefaultParameterBeforeRequired(RuleInfo);

impl DefaultParameterBeforeRequired {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-parameter-before-required",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter with a default value comes before one without",
        ))
    }
}

impl Default for DefaultParameterBeforeRequired {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultParameterBeforeRequired {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PARAM_LIST])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for list in cx.nodes_of(PARAM_LIST) {
            let params: Vec<_> = list
                .children()
                .filter(|p| p.kind() == PARAM && p.first_token().is_none_or(|t| t.kind() != THIS_KW))
                .collect();
            let Some(last_required) = params.iter().rposition(|p| required(*p)) else { continue };
            for param in &params[..last_required] {
                if param.child_token(EQ).is_none() {
                    continue;
                }
                let message = "this default value only applies when `undefined` is passed, as a required parameter follows";
                match param.child(NAME) {
                    Some(name) => cx.report(name, message).emit(),
                    None => cx.report(*param, message).emit(),
                }
            }
        }
    }
}

/// Whether a parameter must be passed: it has no default value, no `?` and is not a rest
/// parameter.
fn required(param: SyntaxNode<'_>) -> bool {
    param.child_token(EQ).is_none()
        && param.child_token(QUESTION).is_none()
        && param.child_token(DOT3).is_none()
}
