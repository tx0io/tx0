use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, EXPR_STMT};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_local_async, enclosing_function, is_async_function, recovered, unparen};

/// `async function save() { ... } async function run() { save(); }`: the promise of an
/// async call that is neither awaited nor handled is dropped. The caller goes on before
/// the work is done, and if it fails, the rejection reaches no `catch` and is reported as
/// unhandled.
///
/// The rule reports calls that are statements of their own, inside an async function
/// where `await` is at hand, of functions that certainly return a promise: async functions
/// and async methods of this file that are not reassigned. Calls in other functions, of
/// imported functions or with `void` in front, which marks a deliberate fire and forget,
/// are left alone.
pub(crate) struct UnawaitedAsyncCall(RuleInfo);

impl UnawaitedAsyncCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-async-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the promise of an async call inside an async function is dropped without `await`",
        ))
    }
}

impl Default for UnawaitedAsyncCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedAsyncCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            if !enclosing_function(stmt).is_some_and(is_async_function) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !calls_local_async(scopes, call) || recovered(stmt) {
                continue;
            }
            cx.report(call, "this async call is not awaited, so its result and errors are lost")
                .note("add `await`, or `void` if running it in the background is meant")
                .emit();
        }
    }
}
