use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, METHOD_CALL, MINUS, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, int_literal, one_line, unparen};
use crate::types::names_class;

/// `Math.min(Math.max(value, 100), 10)` always gives 10: the inner call returns at least
/// 100, and the outer one caps it at 10. The bounds are swapped; meant was
/// `Math.min(Math.max(value, 10), 100)`, which keeps `value` between 10 and 100.
///
/// Reported when both bounds are integer literals and the lower bound passed to `max` is
/// above the upper bound passed to `min`, in either nesting.
pub(crate) struct InvertedClamp(RuleInfo);

impl InvertedClamp {
    pub(crate) fn new() -> Self {
        Self(info(
            "inverted-clamp",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "nested `Math.min` and `Math.max` have their bounds swapped and always give the same value",
        ))
    }
}

impl Default for InvertedClamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvertedClamp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some((outer, inner_call, outer_bound)) = math(&scopes, expr) else { continue };
            let Some((inner, _, inner_bound)) = math(&scopes, inner_call) else { continue };
            let (lower, upper) = match (outer, inner) {
                ("min", "max") => (inner_bound, outer_bound),
                ("max", "min") => (outer_bound, inner_bound),
                _ => continue,
            };
            if lower <= upper {
                continue;
            }
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` always gives the same value"))
                .note(format!(
                    "the lower bound {lower} is above the upper bound {upper}; the bounds are swapped"
                ))
                .emit();
        }
    }
}

/// For `Math.min(a, b)` or `Math.max(a, b)` with one integer literal argument: the method,
/// the other argument and the literal's value.
fn math<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Option<(&'static str, SyntaxNode<'a>, i64)> {
    let call = Call::of(unparen(expr))?;
    let receiver = call.receiver?;
    let name = if call.named("min") {
        "min"
    } else if call.named("max") {
        "max"
    } else {
        return None;
    };
    if call.arg_count() != 2 || !names_class(scopes, receiver, "java.lang.Math") {
        return None;
    }
    let mut args = call.arguments();
    let (a, b) = (args.next()?, args.next()?);
    match (constant(a), constant(b)) {
        (None, Some(v)) => Some((name, a, v)),
        (Some(v), None) => Some((name, b, v)),
        _ => None,
    }
}

fn constant(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        return int_literal(expr.first_token()?.text()).map(|(v, _)| v);
    }
    if expr.kind() == PREFIX_EXPR && expr.first_token()?.kind() == MINUS {
        return constant(expr.first_child()?).map(|v| -v);
    }
    None
}
