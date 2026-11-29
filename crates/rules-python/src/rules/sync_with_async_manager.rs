use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, WITH_ITEM, WITH_STMT};
use tx0_rule::{Context, Rule};

use crate::api::callee;
use crate::scope::Scopes;

use super::info;

/// `asyncio.timeout`, `asyncio.TaskGroup`, `trio.open_nursery`, `anyio.create_task_group` and
/// `aiohttp.ClientSession` implement only `__aenter__` and `__aexit__`; a plain `with` fails
/// with `TypeError` or `AttributeError` when it runs.
pub(crate) struct SyncWithAsyncManager(RuleInfo);

impl SyncWithAsyncManager {
    pub(crate) fn new() -> Self {
        Self(info(
            "sync-with-async-manager",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a plain `with` enters a context manager that only supports `async with`, which raises at run time",
        ))
    }
}

impl Default for SyncWithAsyncManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SyncWithAsyncManager {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("timeout")
            && !text.contains("TaskGroup")
            && !text.contains("nursery")
            && !text.contains("task_group")
            && !text.contains("ClientSession")
        {
            return;
        }
        let names = [
            "asyncio.timeout",
            "asyncio.timeout_at",
            "asyncio.TaskGroup",
            "trio.open_nursery",
            "anyio.create_task_group",
            "aiohttp.ClientSession",
        ];
        let mut scopes = None;
        for stmt in cx.nodes_of(WITH_STMT) {
            if stmt.child_token(ASYNC_KW).is_some() {
                continue;
            }
            for item in stmt.children().filter(|c| c.kind() == WITH_ITEM) {
                let Some(call) = item.first_child() else { continue };
                if !matches!(
                    crate::api::callee_last(call),
                    Some(
                        b"timeout"
                            | b"timeout_at"
                            | b"TaskGroup"
                            | b"open_nursery"
                            | b"create_task_group"
                            | b"ClientSession"
                    )
                ) {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if let Some(name) = callee(scopes, call).filter(|q| names.contains(&q.as_str())) {
                    cx.report(call, format!("`{name}` needs `async with`")).emit();
                }
            }
        }
    }
}
