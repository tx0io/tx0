use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR};
use tx0_rule::{Context, Rule};

use super::facts::int_value;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, recovered};
use crate::types::{type_of, unbox};

/// `flags & 0` is always 0, whatever `flags` holds, and `flags &= 0` clears it. A mask of
/// zero is a typo for another constant, or an `|` that became an `&`.
///
/// Reported is `&` or `&=` with the integer literal 0 as an operand, on integer operands.
pub(crate) struct MaskWithZero(RuleInfo);

impl MaskWithZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "mask-with-zero",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a value is masked with & 0, which is always 0",
        ))
    }
}

impl Default for MaskWithZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MaskWithZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [BINARY_EXPR, ASSIGN_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if op.operator != "&" && op.operator != "&=" {
                    continue;
                }
                let zero_right = int_value(op.right) == Some(0);
                let zero_left = op.operator == "&" && int_value(op.left) == Some(0);
                if !zero_right && !zero_left {
                    continue;
                }
                let other = if zero_right { op.left } else { op.right };
                let integral =
                    type_of(&scopes, other).map(unbox).is_none_or(super::super::types::Type::is_numeric);
                if integral && !recovered(expr) {
                    found.push(expr);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for expr in found {
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` masks with 0, so the result is always 0")).emit();
        }
    }
}
