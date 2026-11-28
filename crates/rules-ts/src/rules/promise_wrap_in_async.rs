use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASYNC_KW, RETURN_STMT};

use super::{calls, info, shape};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// An async function wraps what it returns in a promise and turns what it throws into a
/// rejection, so `return Promise.resolve(value)` and `return Promise.reject(error)` in one
/// wrap twice: `return value` and `throw error` say the same.
///
/// Reported are `return` statements of async functions whose value is a call of
/// `Promise.resolve` or `Promise.reject` on the global `Promise`.
pub(crate) struct PromiseWrapInAsync(RuleInfo);

impl PromiseWrapInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "promise-wrap-in-async",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an async function returns `Promise.resolve` or `Promise.reject` of a value",
        ))
    }
}

impl Default for PromiseWrapInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PromiseWrapInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(RETURN_STMT) {
            let Some(value) = statement.first_child().map(unparen) else { continue };
            let Some(name) = calls::name(value) else { continue };
            if name != b"resolve" && name != b"reject" {
                continue;
            }
            if calls::receiver(value).is_none_or(|r| scopes.global(r) != Some("Promise")) {
                continue;
            }
            let function = statement.ancestors().find(|a| shape::is_function(*a));
            if function.is_none_or(|f| f.child_token(ASYNC_KW).is_none()) {
                continue;
            }
            let message = if name == b"resolve" {
                "an async function wraps its result already; return the value"
            } else {
                "an async function turns a throw into a rejection; throw the error"
            };
            cx.report(value, message).emit();
        }
    }
}
