use tx0_cpp::kind::{AMP, CAPTURE, LAMBDA_CAPTURE, LAMBDA_EXPR};

use crate::cxx::{NamedCall, member_calls, std_name};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A detached thread keeps running after the function that started it returns; a lambda that
/// captures that function's variables by reference then reads and writes freed stack memory.
/// Capturing by value, or joining the thread, keeps the references valid.
pub(crate) struct DetachedThreadCapturesByReference(RuleInfo);

impl DetachedThreadCapturesByReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "detached-thread-captures-by-reference",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-416"],
            "a thread that is detached runs a lambda capturing by reference, which may outlive the variables it refers to",
        ))
    }
}

impl Default for DetachedThreadCapturesByReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DetachedThreadCapturesByReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"detach"]);
        for call in calls {
            let Some(thread) = NamedCall::of(unparen(call.object)) else { continue };
            if std_name(cx, thread.callee, &["thread"]).is_none() {
                continue;
            }
            let Some(arguments) = thread.arguments() else { continue };
            let Some(lambda) = arguments.first().map(|a| unparen(*a)).filter(|a| a.kind() == LAMBDA_EXPR)
            else {
                continue;
            };
            let by_reference = lambda.child(LAMBDA_CAPTURE).is_some_and(|c| {
                c.children().filter(|x| x.kind() == CAPTURE).any(|x| x.child_token(AMP).is_some())
            });
            if !by_reference {
                continue;
            }
            cx.report(lambda, "the detached thread's lambda captures by reference")
                .note("capture by value, or keep the thread and join it")
                .emit();
        }
    }
}
