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
/// and declares no `GlobalScope` of its own, unless the code opts in to the delicate API
/// with `@OptIn(DelicateCoroutinesApi::class)`, which is the decision the rule asks for.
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
            if !names(receiver, "GlobalScope") || call.lambdas().is_empty() || opted_in(cx, node) {
                continue;
            }
            let name = call.name().unwrap_or("launch");
            cx.report(call.callee, format!("`GlobalScope.{name}` starts a coroutine that nothing cancels or waits for"))
                .note("start it in a scope tied to the lifetime of the work, such as one passed in or `coroutineScope`")
                .emit();
        }
    }
}

/// Whether the code opts in to the delicate API on purpose: `@OptIn(DelicateCoroutinesApi::class)`
/// on a declaration around the call, or on the file.
fn opted_in(cx: &Context<'_>, node: tx0_syntax::SyntaxNode<'_>) -> bool {
    let says = |modifiers: tx0_syntax::SyntaxNode<'_>| {
        let t = text(modifiers);
        t.contains("OptIn") && t.contains("DelicateCoroutinesApi")
    };
    let around = node
        .ancestors()
        .filter(|a| matches!(a.kind(), FUN_DECL | CLASS_DECL | OBJECT_DECL | PROPERTY_DECL))
        .filter_map(|a| a.child(MODIFIERS))
        .any(says);
    let text = cx.text();
    around || text.contains("@file:OptIn") && text.contains("DelicateCoroutinesApi")
}
