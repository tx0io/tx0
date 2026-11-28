use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR, INT_LITERAL, LITERAL, MINUS, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{int_literal, operation, recovered, unparen};
use crate::types::{Type, type_of, unbox};

/// `x << 32` with an `int` `x` shifts by 0, not 32: Java uses only the lowest five bits of
/// the distance for an `int` and the lowest six for a `long`. A constant distance outside
/// 0 to 31, or 0 to 63 for a `long`, never does what it says.
///
/// The type of the shifted value must be known from its declaration or a literal. A
/// distance of 64 or more is wrong for both types and is reported whatever the type.
pub(crate) struct ShiftRange(RuleInfo);

impl ShiftRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "shift-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a shift distance is outside the range of the shifted type",
        ))
    }
}

impl Default for ShiftRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShiftRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in crate::syntax::nodes_of_kinds(cx, &[BINARY_EXPR, ASSIGN_EXPR]) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "<<" | ">>" | ">>>" | "<<=" | ">>=" | ">>>=") {
                continue;
            }
            let Some(distance) = constant(op.right) else { continue };
            let (name, bits) = match type_of(&scopes, op.left).map(unbox) {
                Some(Type::Long) => ("long", 64),
                Some(t) if t.is_int_like() => ("int", 32),
                _ if distance >= 64 => ("long", 64),
                _ => continue,
            };
            if (0..bits).contains(&distance) || recovered(expr) {
                continue;
            }
            let effective = distance.rem_euclid(bits);
            cx.report(op.right, format!("shifting an `{name}` by {distance} shifts it by {effective}"))
                .note(format!("only the lowest {} bits of the distance are used", bits.trailing_zeros()))
                .emit();
        }
    }
}

/// The value of an integer literal, possibly negated.
fn constant(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == MINUS) {
        return constant(expr.first_child()?).map(|v| -v);
    }
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token().filter(|t| t.kind() == INT_LITERAL)?;
    int_literal(token.text()).map(|(v, _)| v)
}
