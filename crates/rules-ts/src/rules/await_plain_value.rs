use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, AWAIT_EXPR, BANG, BINARY_EXPR, CLASS_EXPR, FUNCTION_EXPR, LITERAL,
    OBJECT_EXPR, PREFIX_EXPR, TEMPLATE_EXPR, TYPEOF_KW,
};

use super::info;
use crate::syntax::{Constant, constant, operation, recovered, unparen};

/// `await 42`, `await "ready"`, `await [a(), b()]`: awaiting something that is certainly
/// not a promise gives back the same value one tick later. Usually a call or
/// `Promise.all` was meant, as `await Promise.all([a(), b()])`, where the array of
/// promises is otherwise not waited for at all.
///
/// Reported are literals other than `null`, templates, array and object literals,
/// functions and classes, and the results of `!`, `typeof` and of arithmetic and
/// comparison operators. `await null` and `await undefined`, a known way to wait for one
/// tick, are left alone.
pub(crate) struct AwaitPlainValue(RuleInfo);

impl AwaitPlainValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "await-plain-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`await` is applied to a value that is never a promise",
        ))
    }
}

impl Default for AwaitPlainValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwaitPlainValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[AWAIT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(AWAIT_EXPR) {
            let Some(operand) = expr.first_child().map(unparen) else { continue };
            let Some(what) = plain(operand) else { continue };
            if recovered(expr) {
                continue;
            }
            let note = if operand.kind() == ARRAY_EXPR {
                "to wait for the promises in it, write `await Promise.all([...])`"
            } else {
                "the value is not a promise, so `await` only delays it"
            };
            cx.report(expr, format!("this awaits {what}, which is never a promise")).note(note).emit();
        }
    }
}

/// What a value is, for the message, if it is certainly not a promise.
fn plain(operand: SyntaxNode<'_>) -> Option<&'static str> {
    match operand.kind() {
        k if k == LITERAL => match constant(operand) {
            Some(Constant::Null) => None,
            Some(_) => Some("a literal"),
            None => Some("a regular expression"),
        },
        k if k == TEMPLATE_EXPR => Some("a string"),
        k if k == ARRAY_EXPR => Some("an array"),
        k if k == OBJECT_EXPR => Some("an object literal"),
        k if [FUNCTION_EXPR, ARROW_FUNCTION, CLASS_EXPR].contains(&k) => Some("a function"),
        k if k == PREFIX_EXPR => {
            let token = operand.first_token()?;
            (token.kind() == BANG || token.kind() == TYPEOF_KW).then_some("a boolean or string")
        }
        k if k == BINARY_EXPR => {
            let op = operation(operand)?;
            (!matches!(op.operator, "&&" | "||" | "??" | ",")).then_some("the result of an operator")
        }
        _ => None,
    }
}
