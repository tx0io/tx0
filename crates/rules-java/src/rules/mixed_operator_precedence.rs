use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::BINARY_EXPR;

use crate::syntax::operation;

/// `a || b && c`, `x << n + 1` and `mask & flag == 0` are evaluated by precedence rules
/// many readers do not hold in their heads: `&&` before `||`, `+` before `<<`, `==` before
/// `&`. Parentheses state the order.
///
/// Reported is a `&&` directly inside `||`, an arithmetic operator directly inside a shift,
/// and a comparison or arithmetic operator directly inside `&`, `|` or `^`, without
/// parentheses.
pub(crate) struct MixedOperatorPrecedence(RuleInfo);

impl MixedOperatorPrecedence {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-operator-precedence",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "operators of different precedence are mixed without parentheses where their order is easily misread",
        ))
    }
}

impl Default for MixedOperatorPrecedence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedOperatorPrecedence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(outer) = operation(expr) else { continue };
            for operand in [outer.left, outer.right] {
                let Some(inner) = operation(operand).filter(|_| operand.kind() == BINARY_EXPR) else {
                    continue;
                };
                if confusing(outer.operator, inner.operator) {
                    found.push((expr, outer.operator.to_owned(), inner.operator.to_owned()));
                    break;
                }
            }
        }
        for (expr, outer, inner) in found {
            cx.report(
                expr,
                format!("`{inner}` inside `{outer}` relies on precedence; parentheses would show the order"),
            )
            .emit();
        }
    }
}

/// Whether an operator directly inside another is easily misread.
fn confusing(outer: &str, inner: &str) -> bool {
    let arithmetic = matches!(inner, "+" | "-" | "*" | "/" | "%");
    match outer {
        "||" => inner == "&&",
        "<<" | ">>" | ">>>" => arithmetic,
        "&" | "|" | "^" => arithmetic || matches!(inner, "==" | "!=" | "<" | ">" | "<=" | ">="),
        _ => false,
    }
}
