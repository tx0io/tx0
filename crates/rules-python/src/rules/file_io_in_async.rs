use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, CALL_EXPR, FUNCTION_DEF};
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, method_call};
use crate::defs::own_nodes;
use crate::scope::Scopes;

use super::info;

/// `open()`, `Path.read_text()` and their friends block until the operating system answers;
/// inside a coroutine every other task waits meanwhile. `anyio.open_file`, `aiofiles` or
/// `asyncio.to_thread` keep the loop running. Calls in functions nested in the coroutine are
/// left alone.
pub(crate) struct FileIoInAsync(RuleInfo);

impl FileIoInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-io-in-async",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an `async` function opens or reads a file with blocking calls, which stalls the event loop while the disk works",
        ))
    }
}

impl Default for FileIoInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileIoInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("async def") {
            return;
        }
        let mut scopes = None;
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child_token(ASYNC_KW).is_none() {
                continue;
            }
            let calls: Vec<_> = own_nodes(def).filter(|n| n.kind() == CALL_EXPR).collect();
            for call in calls {
                let blocking = match method_call(call) {
                    Some((_, method)) => {
                        matches!(method, b"read_text" | b"write_text" | b"read_bytes" | b"write_bytes")
                    }
                    None => {
                        crate::api::callee_last(call) == Some(b"open") && {
                            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                            builtin_callee(scopes, call) == Some("open")
                        }
                    }
                };
                if blocking {
                    cx.report(call, "this file access blocks the event loop").emit();
                }
            }
        }
    }
}
