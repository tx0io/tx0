use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `suspend fun CoroutineScope.load()`: a function that suspends already runs in a coroutine
/// and can open a scope with `coroutineScope`, while an extension on `CoroutineScope` is meant
/// to start coroutines and return at once. Doing both makes it unclear whether the function
/// waits for the coroutines it starts, and `this` hides the caller's context.
pub(crate) struct SuspendScopeExtension(RuleInfo);

impl SuspendScopeExtension {
    pub(crate) fn new() -> Self {
        Self(info(
            "suspend-coroutine-scope-extension",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "a `suspend` function extends `CoroutineScope`, mixing two ways to run concurrent work",
        ))
    }
}

impl Default for SuspendScopeExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SuspendScopeExtension {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, SUSPEND_KW) {
                continue;
            }
            let Some(receiver) = decl.child(RECEIVER_TYPE).and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if type_name(receiver) != Some("CoroutineScope") {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` both suspends and extends `CoroutineScope`", text(at)))
                .note("drop the receiver and use `coroutineScope { ... }` inside, or drop `suspend`")
                .emit();
        }
    }
}
