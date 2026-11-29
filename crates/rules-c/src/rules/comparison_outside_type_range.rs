use tx0_c::kind::{BINARY_EXPR, EQ2, GT, GT_EQ, LITERAL, LT, LT_EQ, NEQ, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{mirrored, text};
use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{IntWidth, int_width};

/// `unsigned char b; if (b == 256)` or `signed char c; while (c < 200)`: the constant lies
/// outside the values the variable's type can hold, so the comparison has the same result
/// every time. A wider type for the variable, or another constant, was meant.
///
/// The variable must be a `char`, `short` or fixed-width type of 8 or 16 bits as its
/// declaration in the file shows, and the constant written with literals. For a plain
/// `char`, which may be signed or not, only constants outside -128 to 255 count. Testing an
/// unsigned value against zero is left to `unsigned-zero-comparison`.
pub(crate) struct ComparisonOutsideTypeRange(RuleInfo);

impl ComparisonOutsideTypeRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-outside-type-range",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-570"],
            "a small integer variable is compared with a constant outside the range of its type",
        ))
    }
}

impl Default for ComparisonOutsideTypeRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonOutsideTypeRange {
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
            let kind = op.op();
            if ![EQ2, NEQ, LT, LT_EQ, GT, GT_EQ].contains(&kind) {
                continue;
            }
            let (variable, value, kind) = if let Some(v) = literal_constant(op.right) {
                (op.left, v, kind)
            } else if let Some(v) = literal_constant(op.left) {
                (op.right, v, mirrored(kind))
            } else {
                continue;
            };
            let Some(decl) = scopes.decl_of(variable) else { continue };
            let Some(width) = int_width(&decl).filter(|w| w.bits <= 16) else { continue };
            let (low, high) = range(width);
            if width.unsigned && value == 0 {
                continue;
            }
            let Some(always) = outcome(kind, value, low, high) else { continue };
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(
                expr,
                format!(
                    "`{}` holds only values from {low} to {high}, so this comparison is always {always}",
                    text(decl.name)
                ),
            )
            .emit();
        }
    }
}

/// The value of an operand written as a literal, possibly negated.
fn literal_constant(node: SyntaxNode<'_>) -> Option<i128> {
    let node = unparen(node);
    let literal = node.kind() == LITERAL
        || (node.kind() == PREFIX_EXPR && node.first_child().is_some_and(|c| unparen(c).kind() == LITERAL));
    literal.then(|| constant(node)).flatten()
}

/// The values a type can hold; a plain `char` may be signed or not.
fn range(width: IntWidth) -> (i128, i128) {
    let bits = width.bits;
    if width.plain_char {
        (-128, 255)
    } else if width.unsigned {
        (0, (1 << bits) - 1)
    } else {
        (-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
    }
}

/// The result `x kind value` has for every `x` in `low..=high`, if it is the same.
fn outcome(kind: tx0_syntax::SyntaxKind, value: i128, low: i128, high: i128) -> Option<bool> {
    let results = |x: i128| match kind {
        k if k == EQ2 => x == value,
        k if k == NEQ => x != value,
        k if k == LT => x < value,
        k if k == LT_EQ => x <= value,
        k if k == GT => x > value,
        _ => x >= value,
    };
    if (low..=high).contains(&value) {
        return None;
    }
    let first = results(low);
    (results(high) == first).then_some(first)
}
