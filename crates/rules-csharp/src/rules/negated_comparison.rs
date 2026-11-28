use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::PREFIX_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{one_line, operation, unparen};
use crate::types::type_of;

use super::info;

/// `!(a == b)` is `a != b`, and `!(a < b)` is `a >= b` for integers and strings. The direct
/// form is shorter and easier to read. Comparisons of floating-point values are left alone,
/// since `!(a < b)` is also true when either is `NaN`.
pub(crate) struct NegatedComparison(RuleInfo);

impl NegatedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a comparison is negated with `!`, where the opposite operator says it directly",
        ))
    }
}

impl Default for NegatedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["!("]) {
            return;
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.first_token().is_none_or(|t| t.text() != b"!") {
                continue;
            }
            let Some(inner) = expr.first_child() else { continue };
            if inner.kind() != tx0_csharp::kind::PAREN_EXPR {
                continue;
            }
            let Some(op) = operation(unparen(inner)) else { continue };
            let opposite = match op.operator {
                "==" => "!=",
                "!=" => "==",
                "<" | ">" | "<=" | ">="
                    if !floating(op.left)
                        && !floating(op.right)
                        && (type_of(op.left).is_some() || type_of(op.right).is_some()) =>
                {
                    match op.operator {
                        "<" => ">=",
                        ">" => "<=",
                        "<=" => ">",
                        _ => "<",
                    }
                }
                _ => continue,
            };
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` can use `{opposite}` instead of negating")).emit();
        }
    }
}

fn floating(expr: tx0_syntax::SyntaxNode<'_>) -> bool {
    type_of(expr).is_some_and(|t| matches!(t.as_str(), "double" | "float" | "decimal" | "Half"))
}
