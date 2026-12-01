use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::BINARY_EXPR;

use super::contradictory_range_test::{Value, chain, outermost, test};
use super::info;
use crate::syntax::{Constant, operation, same_tokens};

/// `if (mode !== "read" || mode !== "write")`: every value differs from at least one of two
/// different values, so the condition is always true and the check lets everything
/// through. `&&` was meant: neither one nor the other.
///
/// Reported are `||` chains with two tests `!==` of the same operand, named without calls
/// or other effects, against different literals or `undefined`, as
/// `x !== null || x !== undefined`, and two tests `!=` against different literals of the
/// same type. `x != null || x != undefined` tests the same thing twice and is left alone.
pub(crate) struct InequalityOrAlwaysTrue(RuleInfo);

impl InequalityOrAlwaysTrue {
    pub(crate) fn new() -> Self {
        Self(info(
            "inequality-or-always-true",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a value is tested to differ from one value or from another, which every value does",
        ))
    }
}

impl Default for InequalityOrAlwaysTrue {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether two values make `x != a || x != b` always true: different literals of one type
/// that loose equality does not mix up.
fn loosely_different(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Constant(x), Value::Constant(y)) => {
            !matches!(x, Constant::Null) && std::mem::discriminant(x) == std::mem::discriminant(y) && x != y
        }
        _ => false,
    }
}

impl Rule for InequalityOrAlwaysTrue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operation(expr).is_none_or(|o| o.operator != "||") || !outermost(expr, "||") {
                continue;
            }
            let mut operands = Vec::new();
            chain(expr, "||", &mut operands);
            let tests: Vec<_> = operands.iter().take(16).filter_map(|o| test(*o)).collect();
            'pairs: for (i, a) in tests.iter().enumerate() {
                for b in &tests[i + 1..] {
                    let always = match (a.operator, b.operator) {
                        ("!==", "!==") => a.value != b.value,
                        ("!=", "!=") => loosely_different(&a.value, &b.value),
                        _ => false,
                    };
                    if always && same_tokens(a.operand, b.operand) {
                        found.push(expr);
                        break 'pairs;
                    }
                }
            }
        }
        for expr in found {
            cx.report(expr, "every value differs from one of the two, so this condition is always true")
                .note("use `&&` to test that the value is neither")
                .emit();
        }
    }
}
