use tx0_c::kind::{
    CALL_EXPR, DO_STMT, FOR_STMT, FUNCTION_DEF, GOTO_STMT, IF_STMT, MACRO_STMT, NAME_REF, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::is_statement;
use tx0_syntax::SyntaxNode;

/// `if (!q->ready) pthread_cond_wait(&q->cond, &q->lock);`: a wait on a condition variable
/// may return without a signal, and another thread may take what the signal announced
/// before this one runs again. The condition holds only if it is tested again after the
/// wait, so the wait belongs in a loop that tests it: `while (!q->ready) ...`.
///
/// The wait must not stand in any loop of its function, nor in a statement that a macro
/// makes, which may be one, and the function must have no `goto`, since a jump back may make
/// the loop. It is reported when the condition variable is a variable at file scope or a
/// static one, or when the wait is the body of an `if` whose condition tests the state
/// the wait is for: it makes no call and names something the wait is also given, as
/// `if (q->n == 0)` before a wait on `&q->ready`. Functions that wrap a wait for their
/// callers, which loop, wait on what they are given and are left alone.
pub(crate) struct ConditionWaitWithoutLoop(RuleInfo);

impl ConditionWaitWithoutLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-wait-without-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-362"],
            "a thread waits on a condition variable outside a loop, so a wakeup without the condition goes unnoticed",
        ))
    }
}

impl Default for ConditionWaitWithoutLoop {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that wait on a condition variable, which they take first.
const WAITS: &[&[u8]] = &[b"pthread_cond_wait", b"pthread_cond_timedwait", b"cnd_wait", b"cnd_timedwait"];

impl Rule for ConditionWaitWithoutLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["_wait", "cnd_timedwait"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, WAITS);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let looped = call.node.ancestors().take_while(|a| a.kind() != FUNCTION_DEF).any(|a| {
                let kind = a.kind();
                kind == WHILE_STMT || kind == DO_STMT || kind == FOR_STMT || kind == MACRO_STMT
            });
            if looped || function.descendants().any(|n| n.kind() == GOTO_STMT) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(&condition) = args.first() else { continue };
            let names: Vec<SyntaxNode<'_>> =
                condition.descendants().filter(|n| n.kind() == NAME_REF).collect();
            let shared = !names.is_empty()
                && names.iter().all(|n| {
                    scopes
                        .decl_of(*n)
                        .is_some_and(|d| matches!(d.kind, DeclKind::Global | DeclKind::StaticLocal))
                });
            if !(shared || tests_state_of(call.node, &args)) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(
                call.node,
                format!("`{name}` is not in a loop that tests the condition again after it returns"),
            )
            .note("wait in a `while` loop over the condition the signal announces")
            .emit();
        }
    }
}

/// Whether the wait is in the first branch of an `if` whose condition makes no call and
/// names a variable that the arguments of the wait also name.
fn tests_state_of(wait: SyntaxNode<'_>, args: &[SyntaxNode<'_>]) -> bool {
    let Some(stmt) = wait.ancestors().take_while(|a| a.kind() != FUNCTION_DEF).find(|a| a.kind() == IF_STMT)
    else {
        return false;
    };
    let Some(condition) = stmt.children().find(|c| !is_statement(c.kind())) else { return false };
    let then = stmt.children().find(|c| is_statement(c.kind()));
    if !then.is_some_and(|t| wait.ancestors().any(|a| a == t))
        || condition.descendants().any(|n| n.kind() == CALL_EXPR)
    {
        return false;
    }
    condition
        .descendants()
        .filter(|n| n.kind() == NAME_REF)
        .any(|n| args.iter().any(|a| a.descendants().any(|d| d.kind() == NAME_REF && d.text() == n.text())))
}
