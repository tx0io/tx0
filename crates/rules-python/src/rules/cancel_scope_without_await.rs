use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASYNC_KW, AWAIT_EXPR, BLOCK, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR, WITH_ITEM, WITH_STMT,
};
use tx0_rule::{Context, Rule};

use crate::api::callee;
use crate::defs::nodes_within;
use crate::scope::Scopes;

use super::info;

/// Cancellation in asyncio, Trio and `AnyIO` is delivered at `await` points. A
/// `with trio.move_on_after(5):` or `async with asyncio.timeout(5):` block without any `await`,
/// `async for` or `async with` runs to completion however long it takes, and the timeout does
/// nothing. Statements that enter other context managers as well are left alone.
pub(crate) struct CancelScopeWithoutAwait(RuleInfo);

impl CancelScopeWithoutAwait {
    pub(crate) fn new() -> Self {
        Self(info(
            "cancel-scope-without-await",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a timeout or cancel scope wraps code that never awaits, so the timeout can never interrupt it",
        ))
    }
}

impl Default for CancelScopeWithoutAwait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CancelScopeWithoutAwait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("move_on_")
            && !text.contains("fail_")
            && !text.contains("timeout")
            && !text.contains("CancelScope")
        {
            return;
        }
        let names = [
            "trio.move_on_after",
            "trio.move_on_at",
            "trio.fail_after",
            "trio.fail_at",
            "trio.CancelScope",
            "anyio.move_on_after",
            "anyio.fail_after",
            "anyio.CancelScope",
            "asyncio.timeout",
            "asyncio.timeout_at",
        ];
        let mut scopes = None;
        for stmt in cx.nodes_of(WITH_STMT) {
            let timed = stmt
                .children()
                .filter(|c| c.kind() == WITH_ITEM)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .any(|call| {
                    matches!(
                        crate::api::callee_last(call),
                        Some(
                            b"move_on_after"
                                | b"move_on_at"
                                | b"fail_after"
                                | b"fail_at"
                                | b"CancelScope"
                                | b"timeout"
                                | b"timeout_at"
                        )
                    ) && {
                        let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                        callee(scopes, call).is_some_and(|q| names.contains(&q.as_str()))
                    }
                });
            if !timed || stmt.children().filter(|c| c.kind() == WITH_ITEM).count() > 1 {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let stop = [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR];
            let awaits = nodes_within(block, &stop)
                .any(|n| n.kind() == AWAIT_EXPR || n.child_token(ASYNC_KW).is_some());
            if !awaits {
                cx.report(
                    stmt.children().find(|c| c.kind() == WITH_ITEM).unwrap_or(stmt),
                    "nothing in this block awaits, so the timeout cannot interrupt it",
                )
                .emit();
            }
        }
    }
}
