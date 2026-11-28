use tx0_c::kind::{
    BINARY_EXPR, FIELD_EXPR, GT, GT_EQ, INDEX_EXPR, INT_LITERAL, LT, LT_EQ, NAME_REF, PREFIX_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{int_literal, literal_token, may_vary, one_line, operation, unparen};
use crate::types::type_of;

/// `u < 0` and `u >= 0` for an unsigned `u`: an unsigned value is never negative, so the
/// first is always false and the second always true. Usually the variable was meant to be
/// signed, as when a loop counts down with `for (i = n - 1; i >= 0; i--)`, which never ends.
///
/// The type must be certainly unsigned from a declaration in the file: written with
/// `unsigned` or `bool`, or as `size_t` or one of the unsigned types of `stdint.h`, or as a
/// type name declared in the file as one of those. A type name from a header, whose
/// signedness may change with the platform, does not count.
pub(crate) struct UnsignedZeroComparison(RuleInfo);

impl UnsignedZeroComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsigned-zero-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an unsigned value is tested for being negative",
        ))
    }
}

impl Default for UnsignedZeroComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsignedZeroComparison {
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
            let (value, always) = match op.op() {
                k if k == LT && is_zero(op.right) => (op.left, false),
                k if k == GT_EQ && is_zero(op.right) => (op.left, true),
                k if k == GT && is_zero(op.left) => (op.right, false),
                k if k == LT_EQ && is_zero(op.left) => (op.right, true),
                _ => continue,
            };
            let value = unparen(value);
            let object = [NAME_REF, FIELD_EXPR, INDEX_EXPR, PREFIX_EXPR].contains(&value.kind());
            if !object || may_vary(value) || !type_of(&scopes, value).is_some_and(|t| t.is_unsigned()) {
                continue;
            }
            if !as_written(&scopes, expr) {
                continue;
            }
            let text = one_line(cx, value);
            let result = if always { "true" } else { "false" };
            cx.report(expr, format!("`{text}` is unsigned, so this comparison is always {result}"))
                .note("an unsigned value is never negative")
                .emit();
        }
    }
}

fn is_zero(expr: SyntaxNode<'_>) -> bool {
    literal_token(unparen(expr))
        .filter(|t| t.kind() == INT_LITERAL)
        .and_then(|t| int_literal(t.text()))
        .is_some_and(|(v, _, _)| v == 0)
}
