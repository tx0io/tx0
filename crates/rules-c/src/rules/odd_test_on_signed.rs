use tx0_c::kind::{BINARY_EXPR, EQ2, NEQ, PERCENT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `if (n % 2 == 1)`: for a negative odd `n`, `n % 2` is `-1`, so the test fails.
/// `n % 2 != 0` or `n & 1` tests oddness for every value.
///
/// The value must be a variable declared with a signed integer type in the file.
pub(crate) struct OddTestOnSigned(RuleInfo);

impl OddTestOnSigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "odd-test-on-signed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`x % 2 == 1` tests a signed value for being odd, which is false for negative odd numbers",
        ))
    }
}

impl Default for OddTestOnSigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OddTestOnSigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == EQ2 || o.op() == NEQ))
            .collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let (remainder, one) = if crate::facts::constant(op.right) == Some(1) {
                (op.left, op.right)
            } else if crate::facts::constant(op.left) == Some(1) {
                (op.right, op.left)
            } else {
                continue;
            };
            let _ = one;
            let remainder = unparen(remainder);
            let Some(rem) =
                operation(remainder).filter(|o| remainder.kind() == BINARY_EXPR && o.op() == PERCENT)
            else {
                continue;
            };
            if crate::facts::constant(rem.right) != Some(2) {
                continue;
            }
            let signed =
                type_of(&scopes, rem.left).is_some_and(|t| t.derived.is_empty() && t.base == Base::Signed);
            if !signed || !super::as_written(&scopes, expr) {
                continue;
            }
            let value = crate::syntax::one_line(cx, rem.left);
            cx.report(expr, format!("for a negative odd `{value}`, `{value} % 2` is -1"))
                .note("test with `% 2 != 0` or `& 1`")
                .emit();
        }
    }
}
