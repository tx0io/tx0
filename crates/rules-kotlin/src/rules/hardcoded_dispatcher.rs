use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `withContext(Dispatchers.IO)` fixes the threads the code runs on. Passing the dispatcher in,
/// as a constructor parameter or property, lets tests run the code on a test dispatcher and
/// keeps the choice in one place.
///
/// Reported for `Dispatchers.IO`, `Dispatchers.Default` and `Dispatchers.Unconfined` as the
/// context of `withContext`, `launch`, `async`, `flowOn` and `CoroutineScope`.
pub(crate) struct HardcodedDispatcher(RuleInfo);

impl HardcodedDispatcher {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-dispatcher",
            Tier::Strict,
            Level::Warning,
            &["maintainability", "concurrency"],
            "a dispatcher is named in place, which tests cannot replace",
        ))
    }
}

impl Default for HardcodedDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedDispatcher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "withContext" | "launch" | "async" | "flowOn" | "CoroutineScope") {
                continue;
            }
            let Some(context) = call.arg(0, "context") else { continue };
            let context = unparen(context);
            let named = ["Dispatchers.IO", "Dispatchers.Default", "Dispatchers.Unconfined"]
                .iter()
                .find(|d| names(context, d));
            let Some(dispatcher) = named else { continue };
            cx.report(context, format!("`{dispatcher}` is fixed here"))
                .note("inject the dispatcher so that tests can replace it")
                .emit();
        }
    }
}
