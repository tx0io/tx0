use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    ARROW_FUNCTION, ASYNC_KW, AWAIT_EXPR, AWAIT_KW, BLOCK, FOR_OF_STMT, FUNCTION_DECL, FUNCTION_EXPR, METHOD,
    USING_KW, VAR_DECL,
};

use super::info;
use crate::syntax::{is_async_function, own_descendants, token_span};

/// `async function total(items) { return sum(items); }`: a function marked `async` that
/// never awaits anything runs to its end at once and wraps its result in a promise. The
/// marker suggests waiting that does not happen, and callers have to await for no reason.
///
/// Functions with an empty body, as stubs and no-op implementations of an async interface
/// are, are left alone. Some interfaces require a promise, which is why the rule is strict.
pub(crate) struct AsyncWithoutAwait(RuleInfo);

impl AsyncWithoutAwait {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-without-await",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an async function contains no `await`",
        ))
    }
}

impl Default for AsyncWithoutAwait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncWithoutAwait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["async"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("async") {
            return;
        }
        for kind in [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD] {
            for function in cx.nodes_of(kind) {
                if !is_async_function(function) {
                    continue;
                }
                let body =
                    if kind == ARROW_FUNCTION { function.children().last() } else { function.child(BLOCK) };
                let Some(body) = body else { continue };
                if body.kind() == BLOCK && body.children().next().is_none() {
                    continue;
                }
                let awaits = own_descendants(body).into_iter().any(|n| {
                    n.kind() == AWAIT_EXPR
                        || (n.kind() == FOR_OF_STMT && n.child_token(AWAIT_KW).is_some())
                        || (n.kind() == VAR_DECL
                            && n.child_token(USING_KW).is_some()
                            && n.child_token(AWAIT_KW).is_some())
                });
                if awaits || body.kind() == AWAIT_EXPR {
                    continue;
                }
                let Some(keyword) = function.child_token(ASYNC_KW) else { continue };
                cx.report_span(
                    token_span(keyword),
                    crate::symbol(function),
                    "this async function never awaits",
                )
                .emit();
            }
        }
    }
}
