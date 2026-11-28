use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{int_literal, one_line, operation, unparen};

/// `(flags & 0x4) == 0x8` is never true: the mask keeps only bit 2, so the result cannot
/// have bit 3 set. Likewise `(flags | 0x4) == 0x8` is never true, since the result always
/// has bit 2, and `(flags & 0) == 0` is always true. Either the mask or the constant is
/// wrong.
///
/// Reported for `==` and `!=` between a bitwise `&` or `|` with an integer literal and
/// another integer literal, when the outcome follows from the constants alone.
pub(crate) struct ImpossibleMask(RuleInfo);

impl ImpossibleMask {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-mask",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a masked value is compared with a constant it can never equal, or always equals",
        ))
    }
}

impl Default for ImpossibleMask {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleMask {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (masked, target) = match (constant(op.left), constant(op.right)) {
                (None, Some(c)) => (op.left, c),
                (Some(c), None) => (op.right, c),
                _ => continue,
            };
            let Some(mask) = operation(unparen(masked)) else { continue };
            let ((None, Some(value)) | (Some(value), None)) = (constant(mask.left), constant(mask.right))
            else {
                continue;
            };
            let always_equal = match mask.operator {
                "&" if target & !value != 0 => Some(false),
                "&" if value == 0 => Some(true),
                "|" if value & !target != 0 => Some(false),
                _ => None,
            };
            let Some(equal) = always_equal else { continue };
            let outcome = (op.operator == "==") == equal;
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` is always {outcome}"))
                .note("the mask and the constant decide the outcome; one of them is wrong")
                .emit();
        }
    }
}

fn constant(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    int_literal(expr.first_token()?.text()).map(|(v, _)| v)
}
