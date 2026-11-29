use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, react};
use crate::syntax::{arguments, is_async_function, unparen};

/// `useEffect` calls what its callback returns as the cleanup when the component unmounts
/// or the effect runs again. An async callback returns a promise instead, so cleanup never
/// runs and React warns. An async function defined and called inside the effect does the
/// work.
///
/// Reported are async arrow functions and function expressions given as the first argument
/// of `useEffect`, `useLayoutEffect` or `useInsertionEffect`.
pub(crate) struct AsyncEffectCallback(RuleInfo);

impl AsyncEffectCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-effect-callback",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an effect is given an async function, so it returns a promise where React expects a cleanup function",
        ))
    }
}

impl Default for AsyncEffectCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncEffectCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Effect") || !crate::syntax::imports_module(cx, crate::syntax::react_module) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(
                react::hook(call).as_deref(),
                Some("useEffect" | "useLayoutEffect" | "useInsertionEffect")
            ) {
                continue;
            }
            let Some(callback) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            if is_async_function(callback) {
                let Some(keyword) = callback.child_token(tx0_ts::kind::ASYNC_KW) else { continue };
                cx.report_span(
                    crate::syntax::token_span(keyword),
                    crate::symbol(call),
                    "this async effect returns a promise where React expects a cleanup function",
                )
                .emit();
            }
        }
    }
}
