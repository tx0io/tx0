use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A flow must emit from the coroutine that collects it. `flow { withContext(Dispatchers.IO) {
/// emit(load()) } }` emits from another context, and the flow throws `IllegalStateException`
/// the first time it runs. `flowOn` changes the context of the upstream work instead.
///
/// Reported for a call to `emit` or `emitAll` in the lambda of a `withContext` that is itself
/// in the lambda of `flow`.
pub(crate) struct EmitFromOtherContext(RuleInfo);

impl EmitFromOtherContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "flow-emits-from-other-context",
            Tier::Default,
            Level::Error,
            &["bug", "concurrency"],
            "a `flow` builder emits from inside `withContext`, which the flow fails on at run time",
        ))
    }
}

impl Default for EmitFromOtherContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmitFromOtherContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || !matches!(call.name(), Some("emit" | "emitAll")) {
                continue;
            }
            let mut builders = node
                .ancestors()
                .filter(|a| a.kind() == LAMBDA_EXPR)
                .filter_map(|lambda| call_of_lambda(lambda).and_then(Call::name));
            if builders.next() != Some("withContext") || builders.next() != Some("flow") {
                continue;
            }
            cx.report(
                call.callee,
                "a `flow` emits from inside `withContext`, which fails when the flow runs",
            )
            .note("emit outside and move the context switch to `flowOn`")
            .emit();
        }
    }
}
