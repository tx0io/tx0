use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `asyncio.run(main())` inside an `async def`: `asyncio.run` starts a new event loop and
/// refuses to while one is running, so it raises `RuntimeError` when called from a
/// coroutine. Inside one, the coroutine is awaited instead.
///
/// Calls in functions nested in the coroutine are left alone, since those may run in
/// another thread.
pub(crate) struct NestedEventLoop(RuleInfo);

impl NestedEventLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-event-loop",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`asyncio.run` is called inside a coroutine, where a loop is already running",
        ))
    }
}

impl Default for NestedEventLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedEventLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["asyncio.run", "asyncio.run_until_complete"]) {
            let owner = call.ancestors().find(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()));
            if !owner.is_some_and(|d| d.kind() == FUNCTION_DEF && d.child_token(ASYNC_KW).is_some()) {
                continue;
            }
            cx.report(
                call,
                format!("`{name}` inside a coroutine raises `RuntimeError`, since a loop is already running"),
            )
            .note("await the coroutine instead")
            .emit();
        }
    }
}
