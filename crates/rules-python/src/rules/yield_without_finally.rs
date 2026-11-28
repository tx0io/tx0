use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, EXPR_STMT, FINALLY_CLAUSE, FUNCTION_DEF, TRY_STMT, WITH_STMT, YIELD_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::defs::{decorated_with, own_nodes};

/// A `@contextmanager` function with code after its `yield` that is not in a `finally`
/// block or a `with` statement: when the body of the `with` that uses it raises, the
/// exception comes out of the `yield`, and the cleanup after it never runs. Wrapping the
/// `yield` in `try: ... finally:` runs it either way.
///
/// Reported are generators decorated with `contextmanager` or `asynccontextmanager`
/// whose `yield` is not inside a `try` with `finally` or a `with`, and that have
/// statements after the `yield`.
pub(crate) struct YieldWithoutFinally(RuleInfo);

impl YieldWithoutFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "yield-without-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a generator context manager's cleanup after `yield` is skipped when the block raises",
        ))
    }
}

impl Default for YieldWithoutFinally {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a `yield` is protected by a `finally` or a `with` of the function.
fn protected(yield_expr: SyntaxNode<'_>, def: SyntaxNode<'_>) -> bool {
    yield_expr.ancestors().take_while(|a| *a != def).any(|a| {
        a.kind() == WITH_STMT
            || (a.kind() == TRY_STMT && a.child(FINALLY_CLAUSE).is_some())
            || (a.kind() == TRY_STMT && a.children().any(|c| c.kind() == tx0_python::kind::EXCEPT_CLAUSE))
    })
}

impl Rule for YieldWithoutFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !decorated_with(def, &["contextmanager", "asynccontextmanager"]) {
                continue;
            }
            let yields: Vec<_> = own_nodes(def).filter(|n| n.kind() == YIELD_EXPR).collect();
            let [yield_expr] = yields.as_slice() else { continue };
            if protected(*yield_expr, def) {
                continue;
            }
            // The statement of the body that holds the `yield`, and whether more follow.
            let Some(body) = def.child(BLOCK) else { continue };
            let Some(stmt) = yield_expr.ancestors().find(|a| a.parent() == Some(body)) else { continue };
            if stmt.next_sibling().is_none()
                || stmt.kind() != EXPR_STMT && stmt.kind() != tx0_python::kind::ASSIGN_STMT
            {
                continue;
            }
            cx.report(*yield_expr, "the code after this `yield` does not run when the `with` block raises")
                .note("put the `yield` in `try:` and the cleanup in `finally:`")
                .emit();
        }
    }
}
