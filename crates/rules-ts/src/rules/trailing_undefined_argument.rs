use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::arguments;

/// A missing argument is `undefined` already, so passing `undefined` explicitly at the end
/// of the list adds noise and suggests the value matters.
///
/// Reported are calls and `new` expressions whose last argument is the global `undefined`.
pub(crate) struct TrailingUndefinedArgument(RuleInfo);

impl TrailingUndefinedArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "trailing-undefined-argument",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a call passes `undefined` as its last argument, which leaving the argument out does",
        ))
    }
}

impl Default for TrailingUndefinedArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrailingUndefinedArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("undefined)") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            if let Some(last) = arguments(call).last().filter(|a| scopes.global(**a) == Some("undefined")) {
                cx.report(*last, "passing `undefined` last is the same as leaving the argument out").emit();
            }
        }
    }
}
