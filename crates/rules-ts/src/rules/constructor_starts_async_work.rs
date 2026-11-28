use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CALL_EXPR, CONSTRUCTOR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{callee, callee_name, calls_local_async, discarded};

/// A constructor cannot be awaited. Work it starts with `fetch`, `.then(...)` or an async
/// method runs on after the object is returned, so callers use a half-initialized object,
/// and a rejection becomes an unhandled error. A static async factory method can await
/// the work before returning the instance.
///
/// Reported are constructors that call `then`, `fetch`, or an async method of the class on
/// `this` without handling its result.
/// Work that is started on purpose and reports its own errors is common in services that
/// set themselves up, which is why the rule is strict.
pub(crate) struct ConstructorStartsAsyncWork(RuleInfo);

impl ConstructorStartsAsyncWork {
    pub(crate) fn new() -> Self {
        Self(info(
            "constructor-starts-async-work",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a constructor starts asynchronous work whose result and errors nobody waits for",
        ))
    }
}

impl Default for ConstructorStartsAsyncWork {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstructorStartsAsyncWork {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("constructor") {
            return;
        }
        let mut scopes = None;
        for constructor in cx.nodes_of(CONSTRUCTOR) {
            let Some(body) = constructor.child(BLOCK) else { continue };
            for call in crate::syntax::own_descendants(body).into_iter().filter(|n| n.kind() == CALL_EXPR) {
                let then = callee_name(call) == Some("then") && discarded(call);
                let fetch = callee(call).is_some_and(|c| c.text() == b"fetch") && discarded(call);
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let async_method = discarded(call)
                    && callee(call).is_some_and(|c| c.text().starts_with(b"this."))
                    && calls_local_async(scopes, call);
                if then || fetch || async_method {
                    cx.report(call, "this constructor starts asynchronous work that nobody waits for").emit();
                    break;
                }
            }
        }
    }
}
