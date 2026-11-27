use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BANG, CALL_EXPR, CONDITIONAL_EXPR, DO_STMT, FOR_STMT, IF_STMT, PAREN_EXPR, PREFIX_EXPR, WHILE_STMT,
};

use super::boolean_ternary::is_primary;
use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `if (!!value)` and `while (Boolean(next))` convert a value to a boolean where it is
/// tested for truth anyway, so the conversion changes nothing. The same holds for the
/// operand of `!`.
///
/// The conversions are `!!x` and a call of the global `Boolean` with one argument; the
/// places are the conditions of `if`, `while`, `do` and `for`, the test of a conditional
/// expression and the operand of `!`, through parentheses. The fix, which is safe, keeps
/// only the converted value.
pub(crate) struct RedundantBooleanCast(RuleInfo);

impl RedundantBooleanCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-boolean-cast",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "a value is converted to a boolean where it is tested as one already",
        ))
    }
}

impl Default for RedundantBooleanCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantBooleanCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let candidates: Vec<_> = cx.nodes_of(PREFIX_EXPR).chain(cx.nodes_of(CALL_EXPR)).collect();
        for expr in candidates {
            let Some(value) = converted(&scopes, expr) else { continue };
            let Some(context) = tested_in(expr) else { continue };
            let text = cx.text_of(value);
            let replacement = if context == Place::Negation && !is_primary(value) {
                format!("({text})")
            } else {
                text.to_owned()
            };
            cx.report(expr, "this conversion to boolean is redundant where the value is tested for truth")
                .fix(Applicability::Safe, "remove the conversion", vec![replace(expr, replacement)])
                .emit();
        }
    }
}

#[derive(PartialEq, Eq)]
enum Place {
    Condition,
    Negation,
}

/// The value that `!!value` or `Boolean(value)` converts.
fn converted<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    if expr.kind() == PREFIX_EXPR {
        if expr.first_token().is_none_or(|t| t.kind() != BANG) {
            return None;
        }
        let inner = expr.first_child().filter(|i| i.kind() == PREFIX_EXPR)?;
        if inner.first_token().is_none_or(|t| t.kind() != BANG) {
            return None;
        }
        // In `!!!x` the outer pair converts `!x`, which is a boolean already; the inner
        // pair is reported as the operand of `!`.
        return inner
            .first_child()
            .filter(|v| !(v.kind() == PREFIX_EXPR && v.first_token().is_some_and(|t| t.kind() == BANG)));
    }
    if scopes.global(expr.first_child()?) != Some("Boolean") {
        return None;
    }
    match calls::args(expr).as_slice() {
        [only] if only.kind() != tx0_ts::kind::SPREAD_ELEMENT => Some(*only),
        _ => None,
    }
}

/// Where a converted value is tested for truth.
fn tested_in(expr: SyntaxNode<'_>) -> Option<Place> {
    let mut child = expr;
    let mut parent = expr.parent()?;
    while parent.kind() == PAREN_EXPR {
        child = parent;
        parent = parent.parent()?;
    }
    let kind = parent.kind();
    if kind == PREFIX_EXPR && parent.first_token().is_some_and(|t| t.kind() == BANG) {
        return (unparen(child) == expr).then_some(Place::Negation);
    }
    let first = parent.first_child();
    let condition = match kind {
        k if k == IF_STMT || k == WHILE_STMT || k == CONDITIONAL_EXPR => first == Some(child),
        k if k == DO_STMT => parent.children().nth(1) == Some(child),
        k if k == FOR_STMT => is_for_condition(parent, child),
        _ => false,
    };
    condition.then_some(Place::Condition)
}

/// Whether `child` is the condition of a `for` statement, between its two semicolons.
fn is_for_condition(statement: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    use tx0_syntax::Element;
    use tx0_ts::kind::SEMICOLON;
    let mut semicolons = 0;
    for element in statement.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
            Element::Node(n) if n == child => return semicolons == 1,
            _ => {}
        }
    }
    false
}
