use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, EXPR_STMT, PREFIX_EXPR, VOID_KW};

use super::info;
use crate::syntax::{Constant, constant};

/// `void expr` evaluates the expression and gives `undefined`. Used as a value, as in
/// `x = void f()`, it hides that the value of `f()` is dropped.
///
/// Reported are `void` expressions other than `void 0`, where their value is used. A `void`
/// that makes a statement of its own, as `void run();`, or the body of an arrow function,
/// as `() => void save()`, marks a promise as not awaited on purpose or keeps a callback
/// from returning a value; that is what `unawaited-async-call` asks for, and is left alone.
pub(crate) struct VoidDiscardsValue(RuleInfo);

impl VoidDiscardsValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "void-discards-value",
            Tier::All,
            Level::Warning,
            &["style"],
            "the `void` operator discards the value of an expression",
        ))
    }
}

impl Default for VoidDiscardsValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VoidDiscardsValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("void") {
            return;
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.first_token().is_none_or(|t| t.kind() != VOID_KW) {
                continue;
            }
            if expr.first_child().and_then(constant) == Some(Constant::Number(0.0)) {
                continue;
            }
            if expr.parent().is_some_and(|p| p.kind() == EXPR_STMT || p.kind() == ARROW_FUNCTION) {
                continue;
            }
            cx.report(expr, "`void` discards this value").emit();
        }
    }
}
