use tx0_c::kind::{
    AMP2, ASSIGN_EXPR, BINARY_EXPR, DECLARATION, EQ, FOR_STMT, GT, GT_EQ, INIT_DECLARATOR, LT, LT_EQ,
    PAREN_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::parts::{Direction, for_parts, macro_may_change, stepped};
use super::{as_written, info};
use crate::facts::{address_taken, changes, constant, function_of, refers_to};
use crate::scope::{Decl, Scopes};
use crate::syntax::operation;
use crate::types::int_width;

/// `if (i < count)` with `int i` and `size_t count`: the signed operand is converted to
/// unsigned, so -1 is larger than any count. The comparison is correct only while the
/// signed value is not negative.
///
/// The condition of a `for` loop whose signed counter starts at a constant that is not
/// negative and only counts up, `for (int i = 0; i < count; i++)`, is left alone: the
/// counter is never negative there.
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
            if counts_up_from_zero(&scopes, expr, signed) {
                continue;
            }
            let (s, u) = (crate::facts::name_of(signed.name), crate::facts::name_of(unsigned.name));
            cx.report(expr, format!("the signed `{s}` is compared as unsigned with `{u}`")).emit();
        }
    }
}

/// Whether a comparison is (a conjunct of) the condition of a `for` loop whose counter is
/// the variable, starts at a constant that is not negative, and only counts up.
fn counts_up_from_zero(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let mut node = expr;
    let stmt = loop {
        let Some(parent) = node.parent() else { return false };
        if parent.kind() == FOR_STMT {
            break parent;
        }
        let conjunction = parent.kind() == BINARY_EXPR && operation(parent).is_some_and(|o| o.op() == AMP2);
        if !(conjunction || parent.kind() == PAREN_EXPR) {
            return false;
        }
        node = parent;
    };
    let Some(parts) = for_parts(stmt) else { return false };
    let (Some(init), Some(condition), Some(step), Some(body)) =
        (parts.init, parts.condition, parts.step, parts.body)
    else {
        return false;
    };
    if condition != node || !stepped(scopes, step).is_some_and(|(d, way)| d == decl && way == Direction::Up) {
        return false;
    }
    let not_negative = |value: Option<SyntaxNode<'_>>| value.and_then(constant).is_some_and(|v| v >= 0);
    let starts = if init.kind() == DECLARATION {
        decl.node.kind() == INIT_DECLARATOR
            && decl.node.parent() == Some(init)
            && decl.node.child_token(EQ).is_some()
            && not_negative(decl.node.children().last())
    } else {
        init.kind() == ASSIGN_EXPR
            && operation(init).is_some_and(|o| {
                o.op() == EQ && refers_to(scopes, o.left, decl) && not_negative(Some(o.right))
            })
    };
    starts
        && !changes(scopes, condition, decl)
        && !changes(scopes, body, decl)
        && !macro_may_change(scopes, body, decl)
        && function_of(stmt).is_some_and(|f| !address_taken(scopes, f, decl))
}
