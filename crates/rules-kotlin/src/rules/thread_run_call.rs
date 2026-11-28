use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::scope::VarKind;
use crate::syntax::*;

/// `Thread { work() }.run()` calls the thread's task directly on the current thread; no new
/// thread starts. `start()` was meant.
///
/// Reported when the receiver is a `Thread(...)` call or a local variable initialized with one.
pub(crate) struct ThreadRunCall(RuleInfo);

impl ThreadRunCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-run-instead-of-start",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "`run()` is called on a `Thread`, which runs the work on the calling thread",
        ))
    }
}

impl Default for ThreadRunCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadRunCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("run") || call.arg_count() != 0 || !call.lambdas().is_empty() {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let receiver = unparen(receiver);
            let created = match receiver.kind() {
                CALL_EXPR => Some(receiver),
                NAME_REF => scopes
                    .var_of(receiver)
                    .filter(|v| v.kind == VarKind::Local && !v.mutable)
                    .and_then(|v| initializer(scopes.node(v.decl))),
                _ => None,
            };
            let is_thread = created
                .and_then(Call::of)
                .is_some_and(|c| c.callee.kind() == NAME_REF && c.name() == Some("Thread"));
            if !is_thread {
                continue;
            }
            cx.report(call.callee, "`run()` runs the thread's work on the calling thread")
                .note("call `start()` to run it on the new thread")
                .emit();
        }
    }
}
