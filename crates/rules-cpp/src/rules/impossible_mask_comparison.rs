use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP, BINARY_EXPR, EQ2, NEQ, PIPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `(flags & 0x0f) == 0x10` or `(mode | 4) == 2`: the value compared with has bits that the
/// masked side can never have, or lacks bits it always has, so the comparison is always
/// false, or with `!=` always true. Usually the mask or the value is wrong.
///
/// The mask and the value must be constants written with literals and not negative.
pub(crate) struct ImpossibleMaskComparison(RuleInfo);

impl ImpossibleMaskComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-mask-comparison",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-570"],
            "the result of `&` or `|` with a constant is compared with a value it can never equal",
        ))
    }
}

impl Default for ImpossibleMaskComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleMaskComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let (masked, value) = match (masking(op.left), constant(op.right)) {
                (Some(m), Some(v)) => (m, v),
                _ => match (masking(op.right), constant(op.left)) {
                    (Some(m), Some(v)) => (m, v),
                    _ => continue,
                },
            };
            let (operator, mask) = masked;
            if value < 0 || mask < 0 {
                continue;
            }
            let impossible = if operator == AMP { value & !mask != 0 } else { value & mask != mask };
            if !impossible || !as_written(&scopes, expr) {
                continue;
            }
            let always = if op.op() == EQ2 { "false" } else { "true" };
            let symbol = if operator == AMP { "&" } else { "|" };
            cx.report(expr, format!("the result of `{symbol}` with {mask:#x} can never equal {value:#x}, so this is always {always}"))
                .emit();
        }
    }
}

/// The operator and constant of `x & c`, `c & x`, `x | c` or `c | x`.
fn masking(node: SyntaxNode<'_>) -> Option<(tx0_syntax::SyntaxKind, i128)> {
    let node = unparen(node);
    if node.kind() != BINARY_EXPR {
        return None;
    }
    let op = operation(node).filter(|o| o.op() == AMP || o.op() == PIPE)?;
    let mask = constant(op.right).or_else(|| constant(op.left))?;
    Some((op.op(), mask))
}
