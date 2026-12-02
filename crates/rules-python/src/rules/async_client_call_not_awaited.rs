use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, CALL_EXPR, COLON, EQ, EXPR_STMT, FUNCTION_DEF, NAME, PARAM};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{method_call, qualified, sole_value};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// ```python
/// async def save(session: AsyncSession, order):
///     session.add(order)
///     session.commit()
/// ```
/// The methods of asynchronous clients are coroutines: `session.commit()` without `await`
/// makes a coroutine object and throws it away, so nothing is committed, and Python only
/// warns `coroutine ... was never awaited` later, when the object is collected.
///
/// Reported is an expression statement in an `async def` that calls, without `await`, a
/// coroutine method of `httpx.AsyncClient`, `aiohttp.ClientSession`, or `AsyncSession` or
/// `AsyncEngine` of `sqlalchemy` (the session also as `sqlmodel`'s), on a name whose type is known: a
/// parameter annotated with the class, or a name bound once to a call of the class or of
/// `create_async_engine`, directly or by `async with`.
pub(crate) struct AsyncClientCallNotAwaited(RuleInfo);

impl AsyncClientCallNotAwaited {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-client-call-not-awaited",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a coroutine method of an asynchronous client is called without `await`, so it never runs",
        ))
    }
}

impl Default for AsyncClientCallNotAwaited {
    fn default() -> Self {
        Self::new()
    }
}

const HTTP_METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options", "request"];
const SESSION_METHODS: &[&str] = &[
    "execute", "scalar", "scalars", "commit", "rollback", "flush", "refresh", "delete", "get", "close",
    "merge", "run_sync", "stream", "exec",
];

/// The classes, the names that make them, and their coroutine methods.
const CLIENTS: &[(&[&str], &[&str], &[&str])] = &[
    (&["httpx.AsyncClient"], HTTP_METHODS, &["send", "aclose"]),
    (&["aiohttp.ClientSession"], HTTP_METHODS, &["close", "ws_connect"]),
    (
        &[
            "sqlalchemy.ext.asyncio.AsyncSession",
            "sqlalchemy.ext.asyncio.session.AsyncSession",
            "sqlmodel.ext.asyncio.session.AsyncSession",
        ],
        SESSION_METHODS,
        &[],
    ),
    (
        &["sqlalchemy.ext.asyncio.AsyncEngine", "sqlalchemy.ext.asyncio.create_async_engine"],
        &["dispose"],
        &[],
    ),
];

impl Rule for AsyncClientCallNotAwaited {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT]).text(&["Async", "aiohttp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            let Some((receiver, method)) = method_call(call) else { continue };
            let receiver = unparen(receiver);
            if receiver.kind() != NAME {
                continue;
            }
            let method = String::from_utf8_lossy(method).into_owned();
            if !CLIENTS.iter().any(|(_, a, b)| a.contains(&method.as_str()) || b.contains(&method.as_str())) {
                continue;
            }
            let in_async = stmt
                .ancestors()
                .find(|a| a.kind() == FUNCTION_DEF)
                .is_some_and(|def| def.child_token(ASYNC_KW).is_some());
            if !in_async {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(class) = client_type(scopes, receiver) else { continue };
            let Some((_, a, b)) = CLIENTS.iter().find(|(names, _, _)| names.contains(&class.as_str())) else {
                continue;
            };
            if !a.contains(&method.as_str()) && !b.contains(&method.as_str()) {
                continue;
            }
            let name = String::from_utf8_lossy(receiver.text()).into_owned();
            cx.report(
                call,
                format!("`{name}.{method}(...)` is a coroutine that is never awaited, so it never runs"),
            )
            .note("write `await` before the call")
            .emit();
        }
    }
}

/// The dotted name of the class or factory that gave a name its value, if known.
fn client_type(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> Option<String> {
    let Target::Variable(var) = scopes.resolve(name) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    if binding.kind == BindingKind::Parameter && binding.node.kind() == PARAM {
        return annotation(binding.node).and_then(|a| qualified(scopes, a));
    }
    let value = sole_value(scopes, name).map(unparen).filter(|v| v.kind() == CALL_EXPR)?;
    qualified(scopes, value.first_child()?)
}

/// The annotation of a parameter, if it has one.
fn annotation(param: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let colon = param.child_tokens().find(|t| t.kind() == COLON)?.text_range().start;
    let eq = param.child_tokens().find(|t| t.kind() == EQ).map(|t| t.text_range().start);
    param.children().find(|n| n.text_range().start > colon && eq.is_none_or(|e| n.text_range().start < e))
}
