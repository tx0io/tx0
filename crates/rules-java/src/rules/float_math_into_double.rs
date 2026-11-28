use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR, DECLARATOR, METHOD_DECL, RETURN_STMT};

use crate::scope::Scopes;
use crate::syntax::operation;
use crate::types::{Type, declared_type, type_of, variable_type};

/// `double area = width * height;` with `float` operands multiplies in `float`, rounding to
/// about seven digits, and only then widens the result. Declaring the result `double` gives
/// no extra precision unless an operand is converted first.
///
/// Reported is `+`, `-`, `*` or `/` of two `float` operands that initializes or is
/// assigned to a `double` variable, or is returned from a method that returns `double`.
pub(crate) struct FloatMathIntoDouble(RuleInfo);

impl FloatMathIntoDouble {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-math-into-double",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "arithmetic on two `float` values is stored in a `double`, so it was done with float precision before the wider type could help",
        ))
    }
}

impl Default for FloatMathIntoDouble {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatMathIntoDouble {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "+" | "-" | "*" | "/") {
                continue;
            }
            let wanted =
                expr.parent().is_some_and(|p| [DECLARATOR, ASSIGN_EXPR, RETURN_STMT].contains(&p.kind()));
            if !wanted {
                continue;
            }
            if type_of(&scopes, op.left) != Some(Type::Float)
                || type_of(&scopes, op.right) != Some(Type::Float)
            {
                continue;
            }
            let Some(parent) = expr.parent() else { continue };
            let target = if parent.kind() == DECLARATOR {
                scopes.variables().find(|v| v.node == parent).and_then(|v| variable_type(&scopes, v))
            } else if parent.kind() == ASSIGN_EXPR && parent.children().nth(1) == Some(expr) {
                operation(parent).filter(|o| o.operator == "=").and_then(|o| type_of(&scopes, o.left))
            } else if parent.kind() == RETURN_STMT {
                crate::syntax::enclosing(parent)
                    .find(|a| a.kind() == METHOD_DECL)
                    .and_then(crate::decl::return_type)
                    .and_then(|t| declared_type(&scopes, t))
            } else {
                None
            };
            if target == Some(Type::Double) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "this is computed in float precision before it becomes a double").emit();
        }
    }
}
