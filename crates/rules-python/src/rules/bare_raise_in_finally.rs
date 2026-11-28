use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CLASS_DEF, EXCEPT_CLAUSE, FINALLY_CLAUSE, FUNCTION_DEF, LAMBDA_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// A bare `raise` in a `finally` block: it re-raises the exception being handled, but a
/// `finally` block also runs when no exception was raised, and then the `raise` itself
/// fails with `RuntimeError: No active exception to re-raise`, which hides what happened.
///
/// A `raise` in a `finally` block that is itself inside an `except` clause, or that has
/// an `except` clause around it in the `finally` block, re-raises what that clause
/// handles, and is left alone.
pub(crate) struct BareRaiseInFinally(RuleInfo);

impl BareRaiseInFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-raise-in-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a bare `raise` stands in a `finally` block, which also runs without an exception",
        ))
    }
}

impl Default for BareRaiseInFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareRaiseInFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RAISE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(RAISE_STMT) {
            if stmt.first_child().is_some() {
                continue;
            }
            // Inside an `except` clause, at any depth, an exception is being handled.
            let around: Vec<_> = stmt
                .ancestors()
                .take_while(|a| ![FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
                .map(tx0_syntax::SyntaxNode::kind)
                .collect();
            if !around.contains(&FINALLY_CLAUSE) || around.contains(&EXCEPT_CLAUSE) {
                continue;
            }
            cx.report(
                stmt,
                "this `raise` fails with `RuntimeError` when the `finally` block runs without an exception",
            )
            .emit();
        }
    }
}
