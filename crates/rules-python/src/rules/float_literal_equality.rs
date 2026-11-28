use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BANG_EQ, COMPARE_EXPR, EQ_EQ, FLOAT, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::Element;

use crate::syntax::unparen;

use super::info;

/// Most decimal fractions, such as `0.1`, have no exact binary representation, and a value
/// computed by arithmetic often differs from the literal in the last bit: `0.1 + 0.2 == 0.3`
/// is false. `math.isclose` or a tolerance compares what was meant. Literals with an exact
/// binary value, such as `0.5` or `2.0`, are left alone.
pub(crate) struct FloatLiteralEquality(RuleInfo);

impl FloatLiteralEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-literal-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a value is compared with `==` or `!=` to a float literal with a fraction, which binary floating point rarely matches exactly",
        ))
    }
}

impl Default for FloatLiteralEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatLiteralEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                if op.kind() != EQ_EQ && op.kind() != BANG_EQ {
                    continue;
                }
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                if let Some(literal) = [left, right].into_iter().flatten().map(unparen).find(|n| inexact(*n))
                {
                    cx.report(
                        literal,
                        "this float literal is rarely matched exactly; compare with a tolerance",
                    )
                    .emit();
                    break;
                }
            }
        }
    }
}

/// Whether a node is a float literal whose value binary floating point cannot hold exactly.
fn inexact(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    if node.kind() != LITERAL || node.first_token().is_none_or(|t| t.kind() != FLOAT) {
        return false;
    }
    let text = String::from_utf8_lossy(node.text()).replace('_', "");
    if text.contains(['e', 'E']) {
        return false;
    }
    let Some((_, fraction)) = text.split_once('.') else { return false };
    let digits = fraction.trim_end_matches('0');
    if digits.is_empty() {
        return false;
    }
    // A fraction is exact in binary when it is a multiple of a small power of two; the
    // fractions with up to four decimal digits that are exact all end in 5.
    let Ok(value) = digits.parse::<u64>() else { return true };
    let scale = 10u64.pow(u32::try_from(digits.len()).unwrap_or(19).min(19));
    // value / scale is exact in binary when value * 2^k / scale is an integer for small k.
    !(0..=20).any(|k| (u128::from(value) << k) % u128::from(scale) == 0)
}
