use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ, PLUS};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `if (len + n < len)` with a signed `len`, or `if (p + n < p)`: signed overflow and
/// pointer arithmetic past the object are undefined, so the compiler may assume the sum
/// is never smaller and remove the test. Comparing `n` with the room left, as in
/// `n > INT_MAX - len`, tests the same without overflowing.
///
/// The variable must be declared in the file with a signed integer or a pointer type.
pub(crate) struct OverflowCheckReliesOnWrap(RuleInfo);

impl OverflowCheckReliesOnWrap {
    pub(crate) fn new() -> Self {
        Self(info(
            "overflow-check-relies-on-wrap",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-190"],
            "an overflow is tested by comparing `a + b` with `a`, which relies on wrapping that signed integers and pointers do not do",
        ))
    }
}

impl Default for OverflowCheckReliesOnWrap {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverflowCheckReliesOnWrap {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(BINARY_EXPR).collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let (sum, other) = match op.op() {
                k if k == LT || k == GT_EQ => (op.left, op.right),
                k if k == GT || k == LT_EQ => (op.right, op.left),
                _ => continue,
            };
            let sum = unparen(sum);
            let Some(add) = operation(sum).filter(|o| sum.kind() == BINARY_EXPR && o.op() == PLUS) else {
                continue;
            };
            let Some(decl) = scopes.decl_of(other) else { continue };
            let base = [add.left, add.right].into_iter().find(|s| scopes.decl_of(*s) == Some(decl));
            let Some(base) = base else { continue };
            let Some(ty) = type_of(&scopes, base) else { continue };
            let wraps_not = ty.is_pointer() || (ty.derived.is_empty() && ty.base == Base::Signed);
            if !wraps_not || !as_written(&scopes, expr) {
                continue;
            }
            let name = crate::facts::name_of(decl.name);
            let what = if ty.is_pointer() { "pointer arithmetic" } else { "signed arithmetic" };
            cx.report(expr, format!("this test relies on {what} on `{name}` wrapping, which is undefined"))
                .emit();
        }
    }
}
