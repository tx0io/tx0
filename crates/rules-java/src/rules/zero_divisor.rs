use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR};
use tx0_rule::{Context, Rule};

use super::facts::int_value;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, recovered};
use crate::types::{type_of, unbox};

/// `count / 0` and `index % 0` throw an `ArithmeticException` when the dividend is an
/// integer, as the language specification says for integer division and remainder. A zero
/// written as the divisor is usually a placeholder that was never replaced, or a test that
/// went missing.
///
/// Reported is `/`, `%`, `/=` and `%=` with the integer literal `0` as divisor and a
/// dividend whose type this file shows to be an integer type. A floating-point dividend
/// gives infinity or NaN instead and is left alone.
pub(crate) struct ZeroDivisor(RuleInfo);

impl ZeroDivisor {
    pub(crate) fn new() -> Self {
        Self(info(
            "zero-divisor",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an integer is divided by the literal 0, which throws an ArithmeticException",
        ))
    }
}

impl Default for ZeroDivisor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZeroDivisor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [BINARY_EXPR, ASSIGN_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if !matches!(op.operator, "/" | "%" | "/=" | "%=") || int_value(op.right) != Some(0) {
                    continue;
                }
                let integral =
                    type_of(&scopes, op.left).map(unbox).is_some_and(|t| t.is_numeric() && !t.is_floating());
                if integral && !recovered(expr) {
                    found.push(expr);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for expr in found {
            cx.report(expr, "the divisor is 0, so this throws an `ArithmeticException`").emit();
        }
    }
}
