use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CAST_EXPR, INT_KW, LONG_KW, PRIMITIVE_TYPE};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, operation, unparen};

/// `(int) (Math.random() * n)` maps a fraction with 53 random bits onto `n` values, which
/// leaves some values slightly more likely than others and needs a cast. `nextInt(n)` of
/// `Random` or `ThreadLocalRandom` picks each value with the same chance.
///
/// Reported is a cast to `int` or `long` of a product with `Math.random()`, `nextDouble()`
/// or `nextFloat()`.
pub(crate) struct RandomDoubleToInt(RuleInfo);

impl RandomDoubleToInt {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-double-to-int",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a random integer is made by scaling a random fraction and casting it, where `nextInt` gives an evenly spread value directly",
        ))
    }
}

impl Default for RandomDoubleToInt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomDoubleToInt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for cast in cx.nodes_of(CAST_EXPR) {
            let integral = cast
                .first_child()
                .filter(|t| t.kind() == PRIMITIVE_TYPE)
                .is_some_and(|t| t.child_tokens().any(|k| k.kind() == INT_KW || k.kind() == LONG_KW));
            if !integral {
                continue;
            }
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            let Some(op) = operation(operand).filter(|o| o.operator == "*") else { continue };
            if random_fraction(op.left) || random_fraction(op.right) {
                found.push(cast);
            }
        }
        for cast in found {
            cx.report(cast, "a random fraction is scaled and cast; `nextInt` picks evenly").emit();
        }
    }
}

/// Whether an expression is `Math.random()`, `nextDouble()` or `nextFloat()`.
fn random_fraction(expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    if call.arg_count() != 0 {
        return false;
    }
    (call.named("random") && call.receiver.is_some_and(|r| r.text() == b"Math"))
        || ((call.named("nextDouble") || call.named("nextFloat")) && call.receiver.is_some())
}
