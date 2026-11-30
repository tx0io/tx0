use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BLOCK, CALL_EXPR, NAME_REF, RETURN_STMT, TRY_STMT};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{
    callee, calls_local_async, enclosing_function, is_async_function, member, recovered, unparen,
};

/// ```text
/// async function load() {
///   try { return fetchUser(); } catch (e) { return fallback; }
/// }
/// ```
///
/// Returning a promise from a `try` block without `await` leaves the block before the
/// promise settles. If it rejects, the rejection passes the `catch` and the `finally` runs
/// too early: the error handling around it never applies. `return await` keeps the promise
/// inside the `try`.
///
/// The returned call must certainly give a promise, as a call of an async function or
/// method of this file does, a call of the global `fetch` or of `Promise.all`,
/// `Promise.any` or `Promise.race`, or `.then(...)` or `.finally(...)` on one of these.
/// `Promise.reject(...)` is left alone: it rejects on purpose, often to pass an error past
/// the `catch`. A chain with `.catch(...)` handles the rejection itself and is left
/// alone. The `try` must have a `catch` or `finally` in the same async function.
pub(crate) struct ReturnSkipsCatch(RuleInfo);

impl ReturnSkipsCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-skips-catch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a promise returned from a `try` block without `await` escapes its `catch` and `finally`",
        ))
    }
}

impl Default for ReturnSkipsCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnSkipsCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen).filter(|v| v.kind() == CALL_EXPR) else {
                continue;
            };
            let Some(function) = enclosing_function(ret).filter(|f| is_async_function(*f)) else { continue };
            if !in_guarded_try(ret, function) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !gives_promise(scopes, value) || recovered(ret) {
                continue;
            }
            cx.report(
                value,
                "this promise is returned without `await`, so the `catch` around it does not see its errors",
            )
            .note("write `return await` to keep it inside the `try`")
            .emit();
        }
    }
}

/// Whether a statement is inside the protected block of a `try` statement of the same
/// function.
fn in_guarded_try(stmt: SyntaxNode<'_>, function: SyntaxNode<'_>) -> bool {
    let mut child = stmt;
    for ancestor in stmt.ancestors().take_while(|a| *a != function) {
        if ancestor.kind() == TRY_STMT && ancestor.child(BLOCK) == Some(child) {
            return true;
        }
        child = ancestor;
    }
    false
}

/// Whether a call certainly gives a promise that can reject.
fn gives_promise(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    if calls_local_async(scopes, call) {
        return true;
    }
    let Some(target) = callee(call).filter(|_| call.kind() == CALL_EXPR) else { return false };
    if target.kind() == NAME_REF {
        return target.text() == b"fetch" && matches!(scopes.resolve(target), Target::Unknown);
    }
    let Some((object, name)) = member(target) else { return false };
    match name {
        "all" | "any" | "race" => scopes.global(object) == Some("Promise"),
        "then" | "finally" => {
            let object = unparen(object);
            object.kind() == CALL_EXPR && gives_promise(scopes, object)
        }
        _ => false,
    }
}
