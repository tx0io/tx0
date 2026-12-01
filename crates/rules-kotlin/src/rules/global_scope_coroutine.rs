use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `GlobalScope.launch { ... }`: a coroutine in `GlobalScope` belongs to no parent, so it is
/// neither cancelled with the code that started it nor waited for, and its failures reach no
/// caller. The coroutines guide calls the scope delicate for this reason and recommends a scope
/// tied to the lifetime of the work.
///
/// Reported for a call on `GlobalScope` when the file can see `kotlinx.coroutines.GlobalScope`
/// and declares no `GlobalScope` of its own. A call under `@OptIn(DelicateCoroutinesApi::class)`,
/// the opt-in the library asks for, is left alone.
pub(crate) struct GlobalScopeCoroutine(RuleInfo);

impl GlobalScopeCoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-scope-coroutine",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a coroutine is started in `GlobalScope`, which no caller can cancel or wait for",
        ))
    }
}

impl Default for GlobalScopeCoroutine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalScopeCoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imports = Imports::of(cx);
        if !imports.may_refer("GlobalScope", "kotlinx.coroutines.GlobalScope") {
            return;
        }
        let scopes = Scopes::of(cx);
        if scopes.declares("GlobalScope") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(receiver) = call.receiver() else { continue };
            if !names(receiver, "GlobalScope") || call.lambdas().is_empty() {
                continue;
            }
            if opted_in(node) {
                continue;
            }
            let name = call.name().unwrap_or("launch");
            cx.report(call.callee, format!("`GlobalScope.{name}` starts a coroutine that nothing cancels or waits for"))
                .note("start it in a scope tied to the lifetime of the work, such as one passed in or `coroutineScope`")
                .emit();
        }
    }
}

/// Whether the call is under `@OptIn(DelicateCoroutinesApi::class)`, on the file, on a
/// declaration around it or on the expression, which says the use of `GlobalScope` is meant.
fn opted_in(call: tx0_syntax::SyntaxNode<'_>) -> bool {
    let marked = |n: tx0_syntax::SyntaxNode<'_>| {
        n.children().filter(|c| c.kind() == MODIFIERS || c.kind() == ANNOTATION).any(|m| {
            let text = m.text();
            text.windows(5).any(|w| w == b"OptIn") && text.windows(21).any(|w| w == b"DelicateCoroutinesApi")
        })
    };
    call.ancestors().any(marked)
}
