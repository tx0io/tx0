use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{BINARY_EXPR, LITERAL};

use super::facts::int_value;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, unparen};
use crate::types::{type_of, unbox};

/// `total * 1`, `count + 0`, `flags | 0` and `bits << 0` give back their left operand
/// unchanged. They are leftovers from an edit, or a constant that was meant to be another.
/// Tables of constants such as `1 << 0`, whose left operand is a literal too, are left
/// alone.
///
/// Reported is `* 1`, `/ 1`, `+ 0`, `- 0`, `| 0`, `^ 0`, `& -1` and shifts by 0, with a
/// numeric left operand that is not a literal.
pub(crate) struct NoOpArithmetic(RuleInfo);

impl NoOpArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "no-op-arithmetic",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an arithmetic or bit operation leaves its operand unchanged, as x * 1 or x | 0",
        ))
    }
}

impl Default for NoOpArithmetic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoOpArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let Some(value) = int_value(op.right) else { continue };
            let neutral = matches!(
                (op.operator, value),
                ("*" | "/", 1) | ("+" | "-" | "|" | "^" | "<<" | ">>" | ">>>", 0) | ("&", -1)
            );
            if !neutral || unparen(op.left).kind() == LITERAL {
                continue;
            }
            let numeric =
                type_of(&scopes, op.left).map(unbox).is_some_and(super::super::types::Type::is_numeric);
            if numeric {
                found.push((expr, format!("`{}` leaves its left operand unchanged", one_line(cx, expr))));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
