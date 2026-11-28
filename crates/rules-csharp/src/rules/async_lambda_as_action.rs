use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ANONYMOUS_METHOD, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, has_word_modifier};

use super::info;

/// `List<T>.ForEach`, `Parallel.For` and `Parallel.ForEach` take an `Action`, so an `async`
/// lambda given to them becomes an `async void` delegate: each call returns at its first
/// `await`, the loop finishes before the work does, and exceptions are raised where nobody
/// catches them. A `foreach` with `await`, `Task.WhenAll` or `Parallel.ForEachAsync` waits for
/// the work.
pub(crate) struct AsyncLambdaAsAction(RuleInfo);

impl AsyncLambdaAsAction {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-lambda-as-action",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `async` lambda is passed to `ForEach` or `Parallel.For`, which take an action and do not wait for its task",
        ))
    }
}

impl Default for AsyncLambdaAsAction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncLambdaAsAction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["ForEach", "For"]) {
            let parallel = call.receiver_is(&["Parallel", "System.Threading.Tasks.Parallel"]);
            let list_for_each = call.named("ForEach") && call.receiver.is_some() && call.arg_count() == 1;
            if !(parallel || list_for_each) {
                continue;
            }
            let Some(lambda) = call.arguments().find(|a| {
                (a.kind() == LAMBDA_EXPR || a.kind() == ANONYMOUS_METHOD) && has_word_modifier(*a, "async")
            }) else {
                continue;
            };
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(
                lambda,
                format!("this `async` lambda runs as `async void`; `{name}` does not wait for it"),
            )
            .emit();
        }
    }
}
