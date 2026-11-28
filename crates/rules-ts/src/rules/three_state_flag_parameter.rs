use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{PARAM, QUESTION, TYPE_ANNOTATION};

use super::info;

/// An optional boolean `flag?: boolean` has three states, and the code has to decide what
/// `undefined` means each time it reads it. A default value, `flag = false`, gives it two.
///
/// Reported are parameters marked optional with `?` and typed `boolean`, in TypeScript.
pub(crate) struct ThreeStateFlagParameter(RuleInfo);

impl ThreeStateFlagParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "three-state-flag-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a boolean parameter is optional without a default, so it can be `true`, `false` or `undefined`",
        ))
    }
}

impl Default for ThreeStateFlagParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreeStateFlagParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("?: boolean") {
            return;
        }
        for param in cx.nodes_of(PARAM) {
            if param.child_token(QUESTION).is_none() {
                continue;
            }
            let boolean = param
                .child(TYPE_ANNOTATION)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .is_some_and(|t| crate::syntax::simple_type_name(t) == Some("boolean"));
            let in_type = param.ancestors().any(|a| matches!(a.kind(), k if k == tx0_ts::kind::FUNCTION_TYPE || k == tx0_ts::kind::METHOD_SIGNATURE || k == tx0_ts::kind::CALL_SIGNATURE));
            if boolean && !in_type {
                cx.report(
                    param,
                    "this optional boolean can also be `undefined`; a default value gives it two states",
                )
                .emit();
            }
        }
    }
}
