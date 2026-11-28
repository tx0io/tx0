use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `suspend fun updates(): Flow<Int>`: a flow does its work when it is collected, so creating
/// one needs no suspension. The modifier makes callers suspend for nothing, and work done
/// before the flow is returned runs at the call instead of at collection, which surprises
/// callers.
///
/// Reported for `Flow`, `StateFlow` and `SharedFlow` as the declared result.
pub(crate) struct SuspendReturnsFlow(RuleInfo);

impl SuspendReturnsFlow {
    pub(crate) fn new() -> Self {
        Self(info(
            "suspend-function-returns-flow",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "a `suspend` function returns a `Flow`, which is cold and needs no suspension to create",
        ))
    }
}

impl Default for SuspendReturnsFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SuspendReturnsFlow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, SUSPEND_KW) {
                continue;
            }
            let Some(result) = return_type(decl) else { continue };
            let Some(name) = type_name(result) else { continue };
            if !matches!(name, "Flow" | "StateFlow" | "SharedFlow") {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` is `suspend` but returns a `{name}`", text(at)))
                .note("a flow does its work when collected; the function need not suspend")
                .emit();
        }
    }
}
