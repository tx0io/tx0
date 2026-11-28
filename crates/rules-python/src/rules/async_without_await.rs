use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, AWAIT_EXPR, COMP_FOR, FOR_STMT, FUNCTION_DEF, WITH_STMT, YIELD_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::{body, decorators, own_nodes};
use crate::metrics::{name_of, name_span};

/// `async def load(path):` without any `await`, `async for` or `async with` in its body:
/// the function never gives control back to the event loop, so making it a coroutine only
/// costs callers an `await` and hides that it blocks while it runs.
///
/// Left alone are methods and functions with decorators, which may have to be coroutines
/// to fit an interface, async generators, and bodies that are only a docstring, `pass`,
/// `...` or a `raise`, as stubs and abstract methods are.
pub(crate) struct AsyncWithoutAwait(RuleInfo);

impl AsyncWithoutAwait {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-without-await",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an `async` function never awaits anything",
        ))
    }
}

impl Default for AsyncWithoutAwait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncWithoutAwait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child_token(ASYNC_KW).is_none()
                || decorators(def).next().is_some()
                || crate::defs::class_of(def).is_some()
            {
                continue;
            }
            let statements = body(def);
            let stub = statements
                .iter()
                .all(|s| matches!(s.text(), b"pass" | b"...") || s.kind() == tx0_python::kind::RAISE_STMT);
            if stub {
                continue;
            }
            let suspends = own_nodes(def).any(|n| {
                let kind = n.kind();
                kind == AWAIT_EXPR
                    || kind == YIELD_EXPR
                    || ([WITH_STMT, FOR_STMT, COMP_FOR].contains(&kind) && n.child_token(ASYNC_KW).is_some())
            });
            if suspends {
                continue;
            }
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` is `async` but never awaits"),
            )
            .note("make it a plain function, or await what it should wait for")
            .emit();
        }
    }
}
