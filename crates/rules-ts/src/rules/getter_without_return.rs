use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxKind;
use tx0_ts::kind::{BLOCK, GET_ACCESSOR, RETURN_STMT, THROW_STMT};

use super::info;
use crate::syntax::{in_nested_function, member_name_token, never_returns, recovered, token_span};

/// `get name() { this._name; }`: a getter that never returns a value gives `undefined` to
/// everyone who reads the property, which is never what a getter is for. Usually `return`
/// was left out.
///
/// A getter is reported when its body, outside nested functions, has no `return` at all;
/// a bare `return;` says that `undefined` is meant. Getters that throw, as an abstract getter that must be overridden does, or call a
/// function named for not returning, are left alone.
pub(crate) struct GetterWithoutReturn(RuleInfo);

impl GetterWithoutReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "getter-without-return",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a getter has no `return`, so reading the property gives `undefined`",
        ))
    }
}

impl Default for GetterWithoutReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetterWithoutReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[GET_ACCESSOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for getter in cx.nodes_of(GET_ACCESSOR) {
            let Some(body) = getter.child(BLOCK) else { continue };
            let gives_up = body.descendants().any(|n| {
                !in_nested_function(n, body)
                    && (n.kind() == RETURN_STMT
                        || n.kind() == THROW_STMT
                        || never_returns(n)
                        || n.kind() == SyntaxKind::ERROR)
            });
            if gives_up || recovered(getter) {
                continue;
            }
            let message = "this getter never returns a value";
            match member_name_token(getter) {
                Some(name) => cx.report_span(token_span(name), crate::symbol(getter), message).emit(),
                None => cx.report(getter, message).emit(),
            }
        }
    }
}
