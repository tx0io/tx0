use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ANONYMOUS_METHOD, LAMBDA_EXPR, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, has_word_modifier};

use super::info;

/// `Task.Factory.StartNew` does not understand `async` delegates: given an `async` lambda it
/// returns a `Task<Task>` whose outer task completes as soon as the lambda reaches its first
/// `await`. Awaiting that outer task does not wait for the work, and its exceptions are lost
/// in the inner task. `Task.Run` unwraps the inner task; so does `.Unwrap()`.
pub(crate) struct StartNewAsyncLambda(RuleInfo);

impl StartNewAsyncLambda {
    pub(crate) fn new() -> Self {
        Self(info(
            "start-new-async-lambda",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `async` lambda is started with `Task.Factory.StartNew`, whose task ends at the lambda's first `await`",
        ))
    }
}

impl Default for StartNewAsyncLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StartNewAsyncLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["StartNew"]) {
            if !call.receiver.is_some_and(|r| r.text().ends_with(b"Factory")) {
                continue;
            }
            let Some(first) = call.arguments().next() else { continue };
            if !((first.kind() == LAMBDA_EXPR || first.kind() == ANONYMOUS_METHOD)
                && has_word_modifier(first, "async"))
            {
                continue;
            }
            let unwrapped = call
                .node
                .parent()
                .is_some_and(|p| p.kind() == MEMBER_ACCESS && p.text().ends_with(b"Unwrap"));
            if !unwrapped {
                cx.report(
                    call.node,
                    "`StartNew` with an `async` lambda gives a task that ends at the first `await`",
                )
                .note("use `Task.Run`, or call `.Unwrap()` on the result")
                .emit();
            }
        }
    }
}
