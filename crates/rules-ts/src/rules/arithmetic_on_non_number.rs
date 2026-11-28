use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, ARROW_FUNCTION, BINARY_EXPR, FUNCTION_EXPR, OBJECT_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Constant, constant, operation, unparen};

/// Arithmetic converts its operands to numbers. `undefined`, object literals and strings
/// such as `"abc"` convert to `NaN`, which then spreads through every later computation.
/// With `+`, objects and arrays are joined as strings instead.
///
/// Reported are `-`, `*`, `/`, `%` and `**` with an operand that is `undefined`, an object
/// or array literal, a function, or a string literal that is not a number, and `+` with an
/// operand that is `undefined` and another that is not a string.
pub(crate) struct ArithmeticOnNonNumber(RuleInfo);

impl ArithmeticOnNonNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "arithmetic-on-non-number",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "arithmetic is done with `undefined`, an object or array literal, or a string that is not a number, which gives `NaN`",
        ))
    }
}

impl Default for ArithmeticOnNonNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArithmeticOnNonNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "-" | "*" | "/" | "%" | "**" | "+") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let undefined = |n: tx0_syntax::SyntaxNode<'_>| scopes.global(n) == Some("undefined");
            let nan = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                undefined(n)
                    || [OBJECT_EXPR, ARRAY_EXPR, ARROW_FUNCTION, FUNCTION_EXPR].contains(&n.kind())
                    || matches!(constant(n), Some(Constant::String(s)) if s.trim().parse::<f64>().is_err() && !s.trim().is_empty())
            };
            let string = |n: tx0_syntax::SyntaxNode<'_>| {
                matches!(constant(n), Some(Constant::String(_)))
                    || unparen(n).kind() == tx0_ts::kind::TEMPLATE_EXPR
            };
            let bad = if op.operator == "+" {
                (undefined(unparen(op.left)) && !string(op.right))
                    || (undefined(unparen(op.right)) && !string(op.left))
            } else {
                nan(op.left) || nan(op.right)
            };
            if bad {
                cx.report(expr, "this arithmetic has an operand that converts to `NaN`").emit();
            }
        }
    }
}
