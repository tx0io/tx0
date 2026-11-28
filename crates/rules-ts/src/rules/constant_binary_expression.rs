use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, BINARY_EXPR, CLASS_EXPR, FUNCTION_EXPR, LITERAL, NULL_KW, OBJECT_EXPR,
    PREFIX_EXPR, REGEX, TEMPLATE_EXPR, VOID_KW,
};

use super::info;
use crate::syntax::{one_line, operation, recovered, unparen};

/// `options ?? {}` written as `{} ?? options`, or `x === []`: an expression whose outcome
/// does not depend on the value it seems to test.
///
/// Two forms are reported, both decided by syntax alone:
///
/// - `??` whose left side can never be nullish, such as an object, array, function or
///   class literal, a string, number or bigint literal, a template, or the result of an
///   arithmetic, comparison or unary operator other than `void`; or whose left side is
///   always nullish, `null` or `void`. The right side is then never used, or always.
/// - `===` or `!==` with an object, array, function, class or regular expression literal
///   on one side, which creates a new value that nothing else can be identical to.
pub(crate) struct ConstantBinaryExpression(RuleInfo);

impl ConstantBinaryExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-binary-expression",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an operation has the same outcome whatever the values involved",
        ))
    }
}

impl Default for ConstantBinaryExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantBinaryExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|_| !recovered(expr)) else { continue };
            let message = match op.operator {
                "??" => match nullish(unparen(op.left)) {
                    Some(false) => format!(
                        "`{}` is never null or undefined, so the right side of `??` is not used",
                        one_line(cx, op.left)
                    ),
                    Some(true) => format!(
                        "`{}` is always null or undefined, so `??` always gives its right side",
                        one_line(cx, op.left)
                    ),
                    None => continue,
                },
                "===" | "!==" => {
                    let Some(new) = [op.left, op.right].into_iter().find(|n| creates(unparen(*n))) else {
                        continue;
                    };
                    let outcome = if op.operator == "===" { "false" } else { "true" };
                    format!(
                        "`{}` creates a new value, so this comparison is always {outcome}",
                        one_line(cx, new)
                    )
                }
                _ => continue,
            };
            cx.report(expr, message).emit();
        }
    }
}

/// Whether an expression is always nullish, never, or either.
fn nullish(expr: SyntaxNode<'_>) -> Option<bool> {
    let kind = expr.kind();
    if creates(expr) || kind == TEMPLATE_EXPR {
        return Some(false);
    }
    if kind == LITERAL {
        return Some(expr.first_token().is_some_and(|t| t.kind() == NULL_KW));
    }
    if kind == PREFIX_EXPR {
        return Some(expr.first_token().is_some_and(|t| t.kind() == VOID_KW));
    }
    if kind == BINARY_EXPR {
        let operator = operation(expr)?.operator;
        return (!["&&", "||", "??", ","].contains(&operator)).then_some(false);
    }
    None
}

/// Whether evaluating an expression creates a new object.
fn creates(expr: SyntaxNode<'_>) -> bool {
    let kind = expr.kind();
    [OBJECT_EXPR, ARRAY_EXPR, FUNCTION_EXPR, ARROW_FUNCTION, CLASS_EXPR].contains(&kind)
        || (kind == LITERAL && expr.child_token(REGEX).is_some())
}
