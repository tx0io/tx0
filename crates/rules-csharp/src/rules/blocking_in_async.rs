use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IDENT, INVOCATION_EXPR, LAMBDA_EXPR, LOCAL_FUNCTION, MEMBER_ACCESS, METHOD_DECL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, enclosing_body, has_word_modifier, unparen};
use crate::types::declared_type;

/// `task.Result`, `task.Wait()`, `GetAwaiter().GetResult()` and `Thread.Sleep` block the
/// thread an `async` method runs on, which wastes it and can deadlock when the awaited work
/// needs the same context. `await` and `Task.Delay` wait without blocking.
pub(crate) struct BlockingInAsync(RuleInfo);

impl BlockingInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "blocking-in-async",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "an `async` method blocks on a task or sleeps instead of awaiting",
        ))
    }
}

impl Default for BlockingInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockingInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in
            cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)).chain(cx.nodes_of(LAMBDA_EXPR))
        {
            if !is_async(decl) {
                continue;
            }
            for node in decl.descendants() {
                if enclosing_body(node).is_none_or(|b| b.id() != decl.id()) {
                    continue;
                }
                let what = if node.kind() == INVOCATION_EXPR {
                    let Some(call) = Call::of(node) else { continue };
                    if call.named("Wait") && call.receiver.is_some() && call.arg_count() == 0 {
                        "`Wait()` blocks"
                    } else if call.named("GetResult")
                        && call.receiver.is_some_and(|r| r.text().ends_with(b"GetAwaiter()"))
                    {
                        "`GetAwaiter().GetResult()` blocks"
                    } else if call.named("Sleep") && call.receiver_is(&["Thread", "System.Threading.Thread"])
                    {
                        "`Thread.Sleep` blocks"
                    } else {
                        continue;
                    }
                } else if node.kind() == MEMBER_ACCESS {
                    let last = node.child_tokens().filter(|t| t.kind() == IDENT).last();
                    let Some(receiver) = node.first_child() else { continue };
                    if last.is_none_or(|t| t.text() != b"Result") || !looks_like_task(receiver) {
                        continue;
                    }
                    "`.Result` blocks"
                } else {
                    continue;
                };
                cx.report(node, format!("{what} inside an `async` method")).note("await instead").emit();
            }
        }
    }
}

/// Whether a member, local function or lambda is declared `async`.
fn is_async(decl: SyntaxNode<'_>) -> bool {
    has_word_modifier(decl, "async")
}

/// Whether an expression is probably a task: a call of a method whose name ends in
/// `Async`, or a name whose declared type is a task.
pub(super) fn looks_like_task(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if let Some(call) = Call::of(expr) {
        return call.name.text().ends_with(b"Async");
    }
    declared_type(expr).is_some_and(|t| {
        let base = t.split('<').next().unwrap_or(&t).to_owned();
        matches!(base.as_str(), "Task" | "ValueTask" | "System.Threading.Tasks.Task")
    })
}
