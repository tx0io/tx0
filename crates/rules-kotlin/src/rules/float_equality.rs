use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `total == 0.1` compares with the double nearest to 0.1, and arithmetic that should give 0.1
/// often gives a neighbor of it, so the comparison fails. Comparing within a tolerance, or
/// using `BigDecimal` for decimal amounts, says what is meant.
///
/// Reported only for literals that binary floating point cannot represent exactly, so `x ==
/// 0.5` and `x == 0.0` are left alone.
pub(crate) struct FloatEquality(RuleInfo);

impl FloatEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-literal-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a value is compared with `==` to a decimal fraction that no float or double holds exactly",
        ))
    }
}

impl Default for FloatEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ2 | NEQ) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let inexact = |e: SyntaxNode<'_>| is_literal(e, &[FLOAT_LITERAL]) && !exact(text(unparen(e)));
            let literal = if inexact(right) {
                right
            } else if inexact(left) {
                left
            } else {
                continue;
            };
            cx.report(
                node,
                format!(
                    "`{}` is not exactly representable, so `{}` rarely holds",
                    text(unparen(literal)),
                    token_text(op)
                ),
            )
            .note("compare within a tolerance, or use `BigDecimal` for decimal amounts")
            .emit();
        }
    }
}

/// Whether a floating-point literal is exactly representable: a multiple of a small power of
/// two, as 0.5 or 2.25 are.
fn exact(literal: &str) -> bool {
    let digits: String = literal.chars().filter(|&c| c != '_').collect();
    let digits = digits.trim_end_matches(['f', 'F']);
    let Ok(value) = digits.parse::<f64>() else { return true };
    // 2^20 keeps the check within the precision of doubles for literals of usual size.
    let scaled = value * 1_048_576.0;
    scaled.fract() == 0.0 && scaled.abs() < 1e15
}
