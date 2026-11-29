use tx0_c::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::{mirrored, text};
use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};
use crate::types::type_of;

/// `if (p > 0)` or `while (ptr >= 0)`: ordering a pointer against a null pointer constant
/// is not defined by the standard, and where it compiles, `p >= 0` is always true and
/// `p > 0` merely tests for NULL. `p != NULL` was meant.
///
/// The pointer must be a variable declared as a pointer in the file, compared with the
/// literal `0` by `<`, `<=`, `>` or `>=`.
pub(crate) struct PointerOrderedWithZero(RuleInfo);

impl PointerOrderedWithZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-ordered-with-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pointer is compared with zero by `<`, `<=`, `>` or `>=` instead of being tested for NULL",
        ))
    }
}

impl Default for PointerOrderedWithZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerOrderedWithZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if ![LT, LT_EQ, GT, GT_EQ].contains(&op.op()) {
                continue;
            }
            let zero = |n| literal_token(unparen(n)).is_some_and(|t| t.text() == b"0");
            let (pointer, kind) = if zero(op.right) {
                (op.left, op.op())
            } else if zero(op.left) {
                (op.right, mirrored(op.op()))
            } else {
                continue;
            };
            let Some(decl) = scopes.decl_of(pointer) else { continue };
            if !type_of(&scopes, pointer).is_some_and(|t| t.is_pointer()) || !as_written(&scopes, expr) {
                continue;
            }
            let name = text(decl.name);
            let meaning = match kind {
                k if k == GT_EQ => "is always true".to_owned(),
                k if k == LT => "is always false".to_owned(),
                k if k == GT => format!("only tests whether `{name}` is not NULL"),
                _ => format!("only tests whether `{name}` is NULL"),
            };
            cx.report(expr, format!("ordering the pointer `{name}` against zero {meaning}"))
                .note("compare a pointer with NULL by `==` or `!=`")
                .emit();
        }
    }
}
