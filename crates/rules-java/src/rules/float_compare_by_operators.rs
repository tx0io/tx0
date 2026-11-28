use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::CONDITIONAL_EXPR;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::type_of;

/// `a < b ? -1 : a > b ? 1 : 0` returns 0 when either value is NaN, so NaN compares equal to
/// every number and a sort loses its order. `Double.compare` and `Float.compare` order
/// NaN and the zeros consistently.
///
/// Reported is a conditional expression that yields -1 or 1 on a `<` or `>` comparison of
/// two `float` or `double` values and nests another such comparison.
pub(crate) struct FloatCompareByOperators(RuleInfo);

impl FloatCompareByOperators {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-compare-by-operators",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "floating-point values are ordered with `<` and `>` in a three-way comparison, which treats NaN as equal to everything and -0.0 as equal to 0.0",
        ))
    }
}

impl Default for FloatCompareByOperators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatCompareByOperators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            if expr.parent().is_some_and(|p| p.kind() == CONDITIONAL_EXPR) {
                continue;
            }
            let ordering = |cond: SyntaxNode<'_>| {
                operation(unparen(cond)).is_some_and(|op| {
                    matches!(op.operator, "<" | ">")
                        && unparen(op.left).kind() != tx0_java::kind::LITERAL
                        && unparen(op.right).kind() != tx0_java::kind::LITERAL
                        && type_of(&scopes, op.left).is_some_and(crate::types::Type::is_floating)
                        && type_of(&scopes, op.right).is_some_and(crate::types::Type::is_floating)
                })
            };
            let Some(cond) = expr.first_child() else { continue };
            let nested = expr
                .children()
                .skip(1)
                .map(unparen)
                .any(|b| b.kind() == CONDITIONAL_EXPR && b.first_child().is_some_and(ordering));
            let yields_sign =
                expr.children().nth(1).and_then(super::facts::int_value).is_some_and(|v| v == -1 || v == 1);
            if ordering(cond) && nested && yields_sign {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "`Double.compare` orders NaN and the zeros consistently").emit();
        }
    }
}
