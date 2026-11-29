use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::{Edit, Span};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::calls_named;

/// `notify()` wakes one waiting thread, chosen by the runtime. When threads wait for
/// different conditions on the same object, the one woken may not be the one that can
/// proceed, and the others sleep on. `notifyAll()` wakes them all to check their
/// conditions.
pub(crate) struct NotifyOne(RuleInfo);

impl NotifyOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "notify-one",
            Tier::Strict,
            Level::Warning,
            &["smell", "concurrency"],
            "`notify()` wakes a single waiting thread chosen by the runtime",
        ))
    }
}

impl Default for NotifyOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotifyOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["notify"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["notify"]) {
            if !call.named("notify") || call.arg_count() != 0 {
                continue;
            }
            let range = call.name.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "notifyAll".into() };
            cx.report(expr, "`notify()` wakes only one of the waiting threads")
                .note("`notifyAll()` lets every waiting thread check its condition")
                .fix(Applicability::Unsafe, "call `notifyAll()`", vec![edit])
                .emit();
        }
    }
}
