use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Handler()` uses the looper of the thread that creates it, which crashes on a thread without
/// one and runs callbacks on an unexpected thread otherwise. Android deprecates the
/// constructor; `Handler(Looper.getMainLooper())` says which thread is meant.
pub(crate) struct HandlerWithoutLooper(RuleInfo);

impl HandlerWithoutLooper {
    pub(crate) fn new() -> Self {
        Self(info(
            "handler-without-looper",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android"],
            "a `Handler` is created without a `Looper`, taking the current thread's implicitly",
        ))
    }
}

impl Default for HandlerWithoutLooper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HandlerWithoutLooper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || call.name() != Some("Handler")
                || call.arg_count() != 0
                || !call.lambdas().is_empty()
            {
                continue;
            }
            if !Imports::of(cx).may_refer("Handler", "android.os.Handler") {
                continue;
            }
            cx.report(node, "the handler takes the looper of whatever thread creates it")
                .note("pass a looper, such as `Looper.getMainLooper()`")
                .emit();
        }
    }
}
