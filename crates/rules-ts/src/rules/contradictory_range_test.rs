use std::cmp::Ordering::{Equal, Greater, Less};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, NAME_REF};

use super::info;
use crate::syntax::{Constant, constant, may_vary, operation, same_tokens, unparen};

/// `if (n > 10 && n < 5)`, `if (kind === "a" && kind === "b")`: two tests of the same value
/// joined with `&&` that no value passes both of, so the condition is always false and its
/// branch never runs. Usually the bounds were swapped or `||` was meant.
///
/// Reported are `&&` chains with two comparisons of the same operand, named without calls
/// or other effects, against number literals whose ranges do not overlap, as `x > 10` and
/// `x < 5`, `x >= 3` and `x < 3` or `x === 1` and `x > 1`, and two strict equalities of the
/// same operand with different literals. Test files and directories of tests and fixtures,
/// which hold such conditions on purpose as inputs of compilers and minifiers, are left
/// alone.
pub(crate) struct ContradictoryRangeTest(RuleInfo);

impl ContradictoryRangeTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "contradictory-range-test",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two tests joined with `&&` exclude each other, so the condition is never true",
        ))
    }
}

impl Default for ContradictoryRangeTest {
    fn default() -> Self {
        Self::new()
    }
}

/// The most operands of one chain that are compared pairwise.
const MAX_OPERANDS: usize = 16;

/// The operands of a chain of one logical operator, `a && b && c`, left to right. A chain
/// nests once per operator, so it is walked with a stack of its own rather than recursion.
pub(super) fn chain<'a>(expr: SyntaxNode<'a>, operator: &str, out: &mut Vec<SyntaxNode<'a>>) {
    let mut pending = vec![expr];
    while let Some(expr) = pending.pop() {
        let expr = unparen(expr);
        match operation(expr).filter(|o| expr.kind() == BINARY_EXPR && o.operator == operator) {
            Some(o) => {
                pending.push(o.right);
                pending.push(o.left);
            }
            None => out.push(expr),
        }
    }
}

/// Whether a logical expression is the outermost of its chain.
pub(super) fn outermost(expr: SyntaxNode<'_>, operator: &str) -> bool {
    let mut node = expr;
    while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_ts::kind::PAREN_EXPR) {
        node = parent;
    }
    !node
        .parent()
        .is_some_and(|p| p.kind() == BINARY_EXPR && operation(p).is_some_and(|o| o.operator == operator))
}

/// A value a comparison tests against: a literal, or `undefined`.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Constant(Constant),
    Undefined,
}

/// A comparison of an operand with a value: the operand, the operator as if the operand
/// were on the left, and the value.
pub(super) struct Test<'a> {
    pub(super) operand: SyntaxNode<'a>,
    pub(super) operator: &'static str,
    pub(super) value: Value,
}

fn value(expr: SyntaxNode<'_>) -> Option<Value> {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF && expr.text() == b"undefined" {
        return Some(Value::Undefined);
    }
    constant(expr).map(Value::Constant)
}

/// The comparison an expression makes, if it compares an operand without effects with a
/// literal.
pub(super) fn test(expr: SyntaxNode<'_>) -> Option<Test<'_>> {
    let o = operation(unparen(expr)).filter(|_| unparen(expr).kind() == BINARY_EXPR)?;
    let operator: &'static str = match o.operator {
        "===" => "===",
        "!==" => "!==",
        "==" => "==",
        "!=" => "!=",
        "<" => "<",
        "<=" => "<=",
        ">" => ">",
        ">=" => ">=",
        _ => return None,
    };
    let (operand, value, flipped) = match (value(o.left), value(o.right)) {
        (None, Some(v)) => (unparen(o.left), v, false),
        (Some(v), None) => (unparen(o.right), v, true),
        _ => return None,
    };
    if may_vary(operand) || operand.kind() == tx0_ts::kind::LITERAL {
        return None;
    }
    let operator = if flipped {
        match operator {
            "<" => ">",
            "<=" => ">=",
            ">" => "<",
            ">=" => "<=",
            same => same,
        }
    } else {
        operator
    };
    Some(Test { operand, operator, value })
}

/// The set of numbers a test allows, as a lower and an upper bound with whether each is
/// included.
fn range(t: &Test<'_>) -> Option<((f64, bool), (f64, bool))> {
    let Value::Constant(Constant::Number(n)) = t.value else { return None };
    if n.is_nan() {
        return None;
    }
    let inf = f64::INFINITY;
    Some(match t.operator {
        "<" => ((-inf, false), (n, false)),
        "<=" => ((-inf, false), (n, true)),
        ">" => ((n, false), (inf, false)),
        ">=" => ((n, true), (inf, false)),
        "===" => ((n, true), (n, true)),
        _ => return None,
    })
}

/// Whether no value passes both tests.
fn exclusive(a: &Test<'_>, b: &Test<'_>) -> bool {
    if a.operator == "===" && b.operator == "===" {
        return a.value != b.value;
    }
    let (Some((low_a, high_a)), Some((low_b, high_b))) = (range(a), range(b)) else { return false };
    let low = match low_a.0.total_cmp(&low_b.0) {
        Greater => low_a,
        Equal if !low_a.1 => low_a,
        _ => low_b,
    };
    let high = match high_a.0.total_cmp(&high_b.0) {
        Less => high_a,
        Equal if !high_a.1 => high_a,
        _ => high_b,
    };
    match low.0.total_cmp(&high.0) {
        Greater => true,
        Equal => !(low.1 && high.1),
        Less => false,
    }
}

impl Rule for ContradictoryRangeTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Tests and their fixtures hold such conditions on purpose, as inputs of compilers
        // and minifiers.
        if cx.in_test_file() || tx0_rule::in_test_directory(cx.path()) {
            return;
        }
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operation(expr).is_none_or(|o| o.operator != "&&") || !outermost(expr, "&&") {
                continue;
            }
            let mut operands = Vec::new();
            chain(expr, "&&", &mut operands);
            let tests: Vec<_> =
                operands.iter().take(MAX_OPERANDS).map(|o| test(*o).map(|t| (*o, t))).collect();
            'pairs: for (i, a) in tests.iter().enumerate() {
                let Some((node_a, a)) = a else { continue };
                for (node_b, b) in tests[i + 1..].iter().flatten() {
                    if same_tokens(a.operand, b.operand) && exclusive(a, b) {
                        found.push((*node_a, *node_b));
                        break 'pairs;
                    }
                }
            }
        }
        for (a, b) in found {
            cx.report(b, "no value passes both this test and an earlier one joined with `&&`, so the condition is never true")
                .label(a, "excluded by this test")
                .note("check the bounds, or whether `||` was meant")
                .emit();
        }
    }
}
