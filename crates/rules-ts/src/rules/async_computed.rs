use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, OBJECT_EXPR};

use super::{info, vue};
use crate::syntax::{arguments, callee, is_async_function, unparen};

/// Computed properties are evaluated synchronously and cached. An async function returns
/// a promise, so the template renders `[object Promise]` and the value never updates when
/// the promise settles. A watcher or an effect that sets state does asynchronous work.
///
/// Reported are async functions in the `computed` option of components and given to
/// `computed` from Vue.
pub(crate) struct AsyncComputed(RuleInfo);

impl AsyncComputed {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-computed",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue computed property is an async function, so its value is a promise",
        ))
    }
}

impl Default for AsyncComputed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncComputed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(computed) =
                vue::member(options, "computed").and_then(vue::value).filter(|c| c.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for (name, member) in vue::members(computed) {
                if vue::value(member).is_some_and(is_async_function) {
                    cx.report(
                        member,
                        format!("the computed property `{name}` is async, so its value is a promise"),
                    )
                    .emit();
                }
            }
        }
        if !vue::uses_vue(cx) || !cx.text().contains("computed(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_some_and(|c| c.text() == b"computed")
                && arguments(call).first().map(|a| unparen(*a)).is_some_and(is_async_function)
            {
                cx.report(call, "this computed value is async, so its value is a promise").emit();
            }
        }
    }
}
