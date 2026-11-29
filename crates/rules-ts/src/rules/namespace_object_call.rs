use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{callee, recovered};

/// `Math()`, `new JSON()`, `Reflect(target)`: `Math`, `JSON`, `Reflect`, `Atomics` and
/// `Intl` are plain objects that group functions, not functions themselves, so calling
/// one or using it with `new` throws a `TypeError`. A member such as `Math.max` was meant.
///
/// The names must refer to the global objects, not to something the file declares.
pub(crate) struct NamespaceObjectCall(RuleInfo);

impl NamespaceObjectCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "namespace-object-call",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a built-in namespace object such as `Math` or `JSON` is called like a function, which throws",
        ))
    }
}

impl Default for NamespaceObjectCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NamespaceObjectCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["Math", "JSON", "Reflect", "Atomics", "Intl"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Each of the globals is spelled out where it is called.
        let text = cx.text();
        if !text.contains("Math")
            && !text.contains("JSON")
            && !text.contains("Reflect")
            && !text.contains("Atomics")
            && !text.contains("Intl")
        {
            return;
        }
        let mut scopes = None;
        for kind in [CALL_EXPR, NEW_EXPR] {
            for call in cx.nodes_of(kind) {
                let Some(target) = callee(call) else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Some(name @ ("Math" | "JSON" | "Reflect" | "Atomics" | "Intl")) = scopes.global(target)
                else {
                    continue;
                };
                if recovered(call) {
                    continue;
                }
                let how = if kind == NEW_EXPR { "used with `new`" } else { "called" };
                cx.report(call, format!("`{name}` is an object of functions and cannot be {how}")).emit();
            }
        }
    }
}
