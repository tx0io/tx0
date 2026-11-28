use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARG_LIST, ARROW_FUNCTION, ASYNC_KW, BLOCK, CATCH_CLAUSE, FUNCTION_EXPR, NEW_EXPR, TRY_STMT,
};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{recovered, unparen};

/// `new Promise(async (resolve, reject) => ...)`: an exception thrown in an async executor
/// rejects the promise the executor returns, which nobody sees, instead of the one being
/// constructed, which then never settles. An async executor also suggests the promise is
/// not needed, since the async function already is one.
///
/// Only the global `Promise` is checked. An executor whose whole body is a `try` statement
/// with a `catch` clause handles its exceptions itself and is left alone.
pub(crate) struct AsyncPromiseExecutor(RuleInfo);

impl AsyncPromiseExecutor {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-promise-executor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the executor of a new promise is an async function",
        ))
    }
}

impl Default for AsyncPromiseExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncPromiseExecutor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(executor) =
                new.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child).map(unparen)
            else {
                continue;
            };
            let function = executor.kind() == ARROW_FUNCTION || executor.kind() == FUNCTION_EXPR;
            let Some(keyword) = executor.child_token(ASYNC_KW).filter(|_| function) else { continue };
            if guarded(executor) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if new.first_child().and_then(|c| scopes.global(c)) != Some("Promise") || recovered(new) {
                continue;
            }
            let range = keyword.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(new),
                "the executor of a promise should not be async",
            )
            .note("an exception thrown in it is lost, and the promise never settles")
            .emit();
        }
    }
}

/// Whether the body of a function consists of one `try` statement with a `catch` clause.
fn guarded(function: SyntaxNode<'_>) -> bool {
    let Some(body) = function.child(BLOCK) else { return false };
    let mut statements = body.children();
    let only = statements.next().filter(|_| statements.next().is_none());
    only.is_some_and(|s| s.kind() == TRY_STMT && s.child(CATCH_CLAUSE).is_some())
}
