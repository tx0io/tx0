use crate::syntax::{calls_named, in_async};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, BLOCK, IDENT, LAMBDA_EXPR, MEMBER_ACCESS, NAME, NAME_REF, PARAM};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// Blocking on a task holds a thread for the whole wait and, where a synchronization context
/// is present, as in UI code and classic ASP.NET, can deadlock when the task needs that
/// context to finish. Inside `async` methods another rule reports this; here the call is in
/// synchronous code, where it is sometimes the only option, so the rule is strict.
pub(crate) struct SyncOverAsync(RuleInfo);

impl SyncOverAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "sync-over-async",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a task is waited for synchronously with `Wait()`, `.Result` or `GetAwaiter().GetResult()`",
        ))
    }
}

impl Default for SyncOverAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SyncOverAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["GetResult", "Wait"]) {
            if in_async(call.node) {
                continue;
            }
            let message = if call.named("GetResult") {
                let Some(receiver) = call.receiver else { continue };
                if !receiver.text().ends_with(b"GetAwaiter()") {
                    continue;
                }
                "`GetAwaiter().GetResult()` blocks this thread until the task ends"
            } else {
                let Some(receiver) = call.receiver else { continue };
                if call.arg_count() != 0
                    || receiver.text().ends_with(b"Monitor")
                    || receiver.text().ends_with(b"Semaphore")
                {
                    continue;
                }
                let text = receiver.text();
                let task_like = text.ends_with(b"Task") || text.ends_with(b"task") || text.ends_with(b")");
                if !task_like {
                    continue;
                }
                "`Wait()` blocks this thread until the task ends"
            };
            cx.report(call.node, message).emit();
        }
        if !cx.text_has("Result") {
            return;
        }
        let mut found = Vec::new();
        for node in cx.nodes_of(MEMBER_ACCESS) {
            let last = node.child_tokens().filter(|t| t.kind() == IDENT).last();
            if last.is_none_or(|t| t.text() != b"Result") || in_async(node) {
                continue;
            }
            // An assignment to `Result` sets a property of the same name on something else.
            if node.parent().is_some_and(|p| p.kind() == ASSIGN_EXPR && p.first_child() == Some(node)) {
                continue;
            }
            let Some(receiver) = node.first_child() else { continue };
            if super::blocking_in_async::looks_like_task(receiver) && !known_complete(node, receiver) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`.Result` blocks this thread until the task ends").emit();
        }
    }
}

/// Whether the code knows the task has completed before it reads `.Result`: it tests
/// `IsCompleted`, `IsCompletedSuccessfully`, `IsFaulted`, `IsCanceled`, `Status` or `Exception`
/// of the same task, or the
/// task is the parameter of a lambda, as in a continuation that runs when it is done.
fn known_complete(node: SyntaxNode<'_>, receiver: SyntaxNode<'_>) -> bool {
    let receiver = crate::syntax::unparen(receiver);
    if receiver.kind() != NAME_REF {
        return false;
    }
    let name = receiver.text();
    let in_lambda_params = node.ancestors().filter(|a| a.kind() == LAMBDA_EXPR).any(|l| {
        l.descendants()
            .take_while(|d| d.kind() != BLOCK)
            .any(|d| (d.kind() == PARAM || d.kind() == NAME) && d.text() == name)
    });
    if in_lambda_params {
        return true;
    }
    let Some(body) = crate::syntax::enclosing_body(node) else { return false };
    let text = body.text();
    ["IsCompleted", "IsFaulted", "IsCanceled", "Status", "Exception"].iter().any(|member| {
        let probe = [name, b".", member.as_bytes()].concat();
        text.windows(probe.len()).any(|w| w == probe.as_slice())
    })
}
