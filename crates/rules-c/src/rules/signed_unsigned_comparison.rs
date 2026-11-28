use tx0_c::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::operation;
use crate::types::int_width;

/// `if (i < count)` with `int i` and `size_t count`: the signed operand is converted to
/// unsigned, so -1 is larger than any count. The comparison is correct only while the
/// signed value is not negative.
///
/// Both operands must be variables whose types the file shows; `int` against
/// `unsigned short` or `unsigned char`, which converts to `int`, is left alone.
pub(crate) struct SignedUnsignedComparison(RuleInfo);

impl SignedUnsignedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "signed-unsigned-comparison",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a signed variable is compared with an unsigned one, so a negative value compares as a large one",
        ))
    }
}

impl Default for SignedUnsignedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignedUnsignedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(BINARY_EXPR).collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            if ![LT, GT, LT_EQ, GT_EQ].contains(&op.op()) {
                continue;
            }
            let (Some(a), Some(b)) = (scopes.decl_of(op.left), scopes.decl_of(op.right)) else { continue };
            let (Some(wa), Some(wb)) = (int_width(&a), int_width(&b)) else { continue };
            if wa.unsigned == wb.unsigned {
                continue;
            }
            let (signed, unsigned, ws, wu) = if wa.unsigned { (b, a, wb, wa) } else { (a, b, wa, wb) };
            // An unsigned type narrower than the signed one converts to it, keeping values.
            if wu.bits < ws.bits.max(32) || (ws.long && !wu.long) || !as_written(&scopes, expr) {
                continue;
            }
            let (s, u) = (crate::facts::name_of(signed.name), crate::facts::name_of(unsigned.name));
            cx.report(expr, format!("the signed `{s}` is compared as unsigned with `{u}`")).emit();
        }
    }
}
