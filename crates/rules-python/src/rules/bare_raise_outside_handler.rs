use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CLASS_DEF, EXCEPT_CLAUSE, FINALLY_CLAUSE, FUNCTION_DEF, LAMBDA_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::name;

use super::info;

/// `raise` without an expression re-raises the exception being handled; with none, it raises
/// `RuntimeError: No active exception to reraise`. Outside an `except` block that works only
/// when the function is always called from a handler, which is easy to break. Bare `raise`
/// in `finally` and in `__exit__` is left to other checks.
pub(crate) struct BareRaiseOutsideHandler(RuleInfo);

impl BareRaiseOutsideHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-raise-outside-handler",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a bare `raise` stands outside any `except` block, where there may be no exception to raise again",
        ))
    }
}

impl Default for BareRaiseOutsideHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareRaiseOutsideHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(RAISE_STMT) {
            if stmt.first_child().is_some() {
                continue;
            }
            let Some(scope) = stmt.ancestors().find(|a| {
                [EXCEPT_CLAUSE, FINALLY_CLAUSE, FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind())
            }) else {
                cx.report(stmt, "there is no exception to raise again outside an `except` block").emit();
                continue;
            };
            if scope.kind() == FUNCTION_DEF && name(scope) != Some(b"__exit__") {
                cx.report(stmt, "this bare `raise` works only while an exception is being handled").emit();
            }
        }
    }
}
