use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, CALL_EXPR, EXPR_STMT, FUNCTION_DEF, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{callee, guess};
use crate::defs::decorators;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// `asyncio.sleep(1)` or `save(record)` on a line of its own, where `save` is an `async
/// def`: calling a coroutine function only makes a coroutine object, and nothing runs
/// until it is awaited. Python warns `coroutine ... was never awaited` when the object is
/// collected, long after the line that forgot the `await`.
///
/// Reported are expression statements that call `asyncio.sleep`, `asyncio.wait_for`,
/// `asyncio.wait` or `asyncio.open_connection`, or a function of this file
/// defined once with `async def` and without decorators, outside a function nested in it.
pub(crate) struct CoroutineNotAwaited(RuleInfo);

impl CoroutineNotAwaited {
    pub(crate) fn new() -> Self {
        Self(info(
            "coroutine-not-awaited",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a coroutine is created by a call and dropped without being awaited",
        ))
    }
}

impl Default for CoroutineNotAwaited {
    fn default() -> Self {
        Self::new()
    }
}

const COROUTINES: &[&str] = &["asyncio.sleep", "asyncio.wait_for", "asyncio.wait", "asyncio.open_connection"];

/// Whether a callee is an `async def` of this file without decorators, bound once.
fn local_coroutine(scopes: &Scopes<'_>, callee: SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(callee) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    binding.kind == BindingKind::Function
        && binding.node.kind() == FUNCTION_DEF
        && binding.node.child_token(ASYNC_KW).is_some()
        && decorators(binding.node).next().is_none()
        && !crate::defs::is_generator(binding.node)
}

impl Rule for CoroutineNotAwaited {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            let Some(target) = call.first_child() else { continue };
            let last = crate::api::callee_last(call);
            let library = matches!(last, Some(b"sleep" | b"wait_for" | b"wait" | b"open_connection"))
                && guess(cx, target).is_some_and(|g| COROUTINES.contains(&g.as_str()));
            let local = target.kind() == NAME;
            if !library && !local {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let name = if library {
                match callee(scopes, call).filter(|q| COROUTINES.contains(&q.as_str())) {
                    Some(name) => name,
                    None => continue,
                }
            } else if local_coroutine(scopes, target) {
                String::from_utf8_lossy(target.text()).into_owned()
            } else {
                continue;
            };
            cx.report(
                call,
                format!("`{name}(...)` makes a coroutine that is never awaited, so it never runs"),
            )
            .note("write `await` before the call, or schedule it as a task")
            .emit();
        }
    }
}
