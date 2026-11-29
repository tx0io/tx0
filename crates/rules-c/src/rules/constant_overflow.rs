use tx0_c::kind::{BINARY_EXPR, INT_LITERAL, MINUS, PLUS, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{int_literal, literal_token, operation, unparen};

/// `365 * 24 * 60 * 60 * 1000`: every operand is an `int`, so the product is computed in
/// `int` and overflows before it is assigned to anything wider, which is undefined
/// behavior and in practice wraps to a wrong value. A suffix such as `1000LL` on one
/// operand makes the arithmetic wide enough.
///
/// Only sums, differences and products of decimal literals without suffixes count, whose
/// type is `int` whatever the platform; the expression reported is the first one whose
/// operands fit in `int` and whose result does not.
pub(crate) struct ConstantOverflow(RuleInfo);

impl ConstantOverflow {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-overflow",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-190"],
            "arithmetic on `int` constants overflows the range of `int`",
        ))
    }
}

impl Default for ConstantOverflow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantOverflow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if ![STAR, PLUS, MINUS].contains(&op.op()) {
                continue;
            }
            let (Some(a), Some(b)) = (int_value(op.left), int_value(op.right)) else { continue };
            let k = op.op();
            let result = if k == STAR {
                a * b
            } else if k == PLUS {
                a + b
            } else {
                a - b
            };
            if i128::from(i32::MIN) <= result && result <= i128::from(i32::MAX) {
                continue;
            }
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, format!("this `int` arithmetic gives {result}, which does not fit in `int`"))
                .note("give one operand a wider type, as with the suffix `LL`")
                .emit();
        }
    }
}

/// The value of an expression of decimal `int` literals without suffixes, joined by `+`,
/// `-` and `*`, if every step stays within `int`.
fn int_value(node: SyntaxNode<'_>) -> Option<i128> {
    int_value_within(node, 0)
}

/// Operators an expression may nest to have a value. A chain of operators is a tree as deep
/// as it is long, and the recursion must not exhaust the stack.
const DEPTH: u32 = 64;

fn int_value_within(node: SyntaxNode<'_>, depth: u32) -> Option<i128> {
    if depth > DEPTH {
        return None;
    }
    let node = unparen(node);
    if let Some(token) = literal_token(node) {
        let text = token.text();
        if token.kind() != INT_LITERAL
            || !text.iter().all(u8::is_ascii_digit)
            || (text.len() > 1 && text[0] == b'0')
        {
            return None;
        }
        let (value, _, _) = int_literal(text)?;
        let value = i128::from(value);
        return (value <= i128::from(i32::MAX)).then_some(value);
    }
    if node.kind() == tx0_c::kind::PREFIX_EXPR && node.child_token(MINUS).is_some() {
        return int_value_within(node.first_child()?, depth + 1).map(|v| -v);
    }
    let op = operation(node).filter(|_| node.kind() == BINARY_EXPR)?;
    let (a, b) = (int_value_within(op.left, depth + 1)?, int_value_within(op.right, depth + 1)?);
    let k = op.op();
    let result = if k == STAR {
        a * b
    } else if k == PLUS {
        a + b
    } else if k == MINUS {
        a - b
    } else {
        return None;
    };
    (i128::from(i32::MIN) <= result && result <= i128::from(i32::MAX)).then_some(result)
}
