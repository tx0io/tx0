use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{BINARY_EXPR, METHOD_CALL};

use crate::scope::Scopes;
use crate::syntax::{one_line, operation};
use crate::types::{Type, type_of, unbox};

/// `if (user != null & user.isActive())` evaluates both sides, so it throws a
/// `NullPointerException` for a null `user`; `&&` would stop after the first. With
/// booleans, `&` and `|` always evaluate their right operand, which is rarely what a
/// condition means.
///
/// Reported is `&` or `|` between two operands of type `boolean`, as this file shows,
/// whose right operand calls a method or compares.
pub(crate) struct NonShortCircuitLogic(RuleInfo);

impl NonShortCircuitLogic {
    pub(crate) fn new() -> Self {
        Self(info(
            "non-short-circuit-logic",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "boolean conditions are joined with & or | instead of && or ||, so both sides always run",
        ))
    }
}

impl Default for NonShortCircuitLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NonShortCircuitLogic {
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
            if op.operator != "&" && op.operator != "|" {
                continue;
            }
            let boolean = |e| type_of(&scopes, e).map(unbox) == Some(Type::Boolean);
            let work = std::iter::once(op.right).chain(op.right.descendants()).any(|n| {
                n.kind() == METHOD_CALL
                    || operation(n)
                        .is_some_and(|o| matches!(o.operator, "==" | "!=" | "<" | ">" | "<=" | ">="))
            });
            if boolean(op.left) && boolean(op.right) && work {
                let short = if op.operator == "&" { "&&" } else { "||" };
                found.push((
                    expr,
                    format!("`{}` always evaluates both sides; `{short}` stops early", one_line(cx, expr)),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
