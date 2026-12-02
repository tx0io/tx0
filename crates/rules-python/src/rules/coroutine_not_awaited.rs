use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, ASYNC_KW, ATTRIBUTE_EXPR, BLOCK, CALL_EXPR, CLASS_DEF, EXPR_STMT, FUNCTION_DEF, IDENT, NAME,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{callee, guess, sole_value};
use crate::defs::decorators;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// `asyncio.sleep(1)` or `save(record)` on a line of its own, where `save` is an `async
/// def`: calling a coroutine function only makes a coroutine object, and nothing runs
/// until it is awaited. Python warns `coroutine ... was never awaited` when the object is
/// collected, long after the line that forgot the `await`.
///
/// Reported are expression statements that call `asyncio.sleep`, `asyncio.wait_for`,
/// `asyncio.wait`, `asyncio.open_connection`, `asyncio.open_unix_connection`,
/// `asyncio.create_subprocess_exec`, `asyncio.create_subprocess_shell`,
/// `asyncio.start_server`, `asyncio.start_unix_server` or `asyncio.to_thread`, or a
/// function of this file
/// defined once with `async def` and without decorators, outside a function nested in it,
/// and calls of such a method of a class of this file, as `self.save(record)` in another
/// method of the class or `job.run()` on a name bound once to `Job(...)`.
pub(crate) struct CoroutineNotAwaited(RuleInfo);

impl CoroutineNotAwaited {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "coroutine-not-awaited",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a coroutine is created by a call and dropped without being awaited",
        );
        info.version = 3;
        Self(info)
    }
}

impl Default for CoroutineNotAwaited {
    fn default() -> Self {
        Self::new()
    }
}

const COROUTINES: &[&str] = &[
    "asyncio.sleep",
    "asyncio.wait_for",
    "asyncio.wait",
    "asyncio.open_connection",
    "asyncio.open_unix_connection",
    "asyncio.create_subprocess_exec",
    "asyncio.create_subprocess_shell",
    "asyncio.start_server",
    "asyncio.start_unix_server",
    "asyncio.to_thread",
];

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

/// Whether `receiver.name` is a coroutine method: `receiver` is `self` in a method of a
/// class, or a name bound once to a call of a class of this file, and that class defines
/// `name` once with `async def`, without decorators, and assigns nothing else to it.
fn method_coroutine(scopes: &Scopes<'_>, target: SyntaxNode<'_>) -> bool {
    let (Some(receiver), Some(name)) = (target.first_child(), target.child_token(IDENT)) else {
        return false;
    };
    let class = if receiver.text() == b"self" {
        let Some(def) = receiver.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { return false };
        let first = crate::defs::Params::of(def)
            .and_then(|p| p.positional.first().copied())
            .and_then(|p| p.child_token(IDENT))
            .is_some_and(|t| t.text() == b"self");
        if !first || decorators(def).next().is_some() {
            return false;
        }
        crate::defs::class_of(def)
    } else {
        sole_value(scopes, receiver)
            .map(unparen)
            .filter(|v| v.kind() == CALL_EXPR)
            .and_then(SyntaxNode::first_child)
            .filter(|c| c.kind() == NAME)
            .and_then(|c| match scopes.resolve(c) {
                Target::Variable(var) => {
                    let mut bindings = scopes.bindings(var);
                    match (bindings.next(), bindings.next()) {
                        (Some(b), None) if b.kind == BindingKind::Class => Some(b.node),
                        _ => None,
                    }
                }
                _ => None,
            })
    };
    let Some(class) = class.filter(|c| c.kind() == CLASS_DEF) else { return false };
    let Some(body) = class.child(BLOCK) else { return false };
    let name = name.text();
    let mut found = false;
    for stmt in body.children() {
        let defines =
            stmt.kind() == FUNCTION_DEF && stmt.child_token(IDENT).is_some_and(|t| t.text() == name);
        if defines {
            if found
                || stmt.child_token(ASYNC_KW).is_none()
                || decorators(stmt).next().is_some()
                || crate::defs::is_generator(stmt)
            {
                return false;
            }
            found = true;
        } else if stmt.kind() != FUNCTION_DEF
            && stmt.descendants().any(|n| n.kind() == NAME && n.text() == name)
        {
            return false;
        }
    }
    // An assignment to `x.name` anywhere in the class may put something else on the instance.
    found
        && !class.descendants().filter(|n| n.kind() == ASSIGN_STMT).any(|stmt| {
            let mut parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            parts.pop();
            parts
                .into_iter()
                .flat_map(|t| std::iter::once(t).chain(t.descendants()))
                .any(|t| t.kind() == ATTRIBUTE_EXPR && t.child_token(IDENT).is_some_and(|i| i.text() == name))
        })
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
            let library = matches!(
                last,
                Some(
                    b"sleep"
                        | b"wait_for"
                        | b"wait"
                        | b"open_connection"
                        | b"open_unix_connection"
                        | b"create_subprocess_exec"
                        | b"create_subprocess_shell"
                        | b"start_server"
                        | b"start_unix_server"
                        | b"to_thread"
                )
            ) && guess(cx, target).is_some_and(|g| COROUTINES.contains(&g.as_str()));
            let local = target.kind() == NAME;
            let member =
                target.kind() == ATTRIBUTE_EXPR && target.first_child().is_some_and(|r| r.kind() == NAME);
            if !library && !local && !member {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let name = if library {
                match callee(scopes, call).filter(|q| COROUTINES.contains(&q.as_str())) {
                    Some(name) => name,
                    None => continue,
                }
            } else if (local && local_coroutine(scopes, target))
                || (member && method_coroutine(scopes, target))
            {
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
