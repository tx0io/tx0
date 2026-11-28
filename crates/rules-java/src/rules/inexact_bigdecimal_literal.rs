use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    ARG_LIST, CLASS_BODY, CLASS_TYPE, FLOAT_LITERAL, LITERAL, MINUS, NEW_EXPR, PREFIX_EXPR,
};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{recovered, unparen};
use crate::types::{Type, declared_type};

/// `new BigDecimal(0.1)` is the exact value of the `double` nearest to 0.1, which is
/// 0.1000000000000000055511151231257827..., not 0.1. `new BigDecimal("0.1")` and
/// `BigDecimal.valueOf(0.1)` are 0.1.
///
/// Only literals whose value a `double`, or a `float` for literals with an `f`, cannot hold
/// exactly are reported: `new BigDecimal(0.5)` is exact. The fix writes the literal as a
/// string, which changes the value to the one written, so it is offered as unsafe.
pub(crate) struct InexactBigdecimalLiteral(RuleInfo);

impl InexactBigdecimalLiteral {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "inexact-bigdecimal-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `BigDecimal` is made from a floating-point literal it cannot hold exactly",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for InexactBigdecimalLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InexactBigdecimalLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR]).text(&["BigDecimal"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The class is named where it is created.
        if !cx.text().contains("BigDecimal") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(NEW_EXPR) {
            if expr.child(CLASS_BODY).is_some() || recovered(expr) {
                continue;
            }
            let Some(ty) = expr.child(CLASS_TYPE) else { continue };
            if declared_type(&scopes, ty) != Some(Type::Class("java.math.BigDecimal")) {
                continue;
            }
            let Some(arg) = expr.child(ARG_LIST).and_then(SyntaxNode::first_child) else { continue };
            let Some(literal) = float_literal(arg) else { continue };
            let Ok(text) = std::str::from_utf8(literal.text()) else { continue };
            if exact(text) != Some(false) {
                continue;
            }
            let digits = text.trim_end_matches(['d', 'D', 'f', 'F']).replace('_', "");
            let written = cx.text_of(unparen(arg)).replace(text, &digits);
            cx.report(
                arg,
                format!(
                    "`{text}` is not exactly representable; the `BigDecimal` gets a slightly different value"
                ),
            )
            .note(format!("`new BigDecimal(\"{written}\")` is exactly {written}"))
            .fix(
                Applicability::Unsafe,
                "write the value as a string",
                vec![replace(unparen(arg), format!("\"{written}\""))],
            )
            .emit();
        }
    }
}

/// The literal of a floating-point literal argument, possibly negated.
fn float_literal(arg: SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxToken<'_>> {
    let mut arg = unparen(arg);
    if arg.kind() == PREFIX_EXPR && arg.first_token().is_some_and(|t| t.kind() == MINUS) {
        arg = unparen(arg.first_child()?);
    }
    if arg.kind() != LITERAL {
        return None;
    }
    arg.first_token().filter(|t| t.kind() == FLOAT_LITERAL)
}

/// Whether a decimal floating-point literal is exactly representable in its type: `None`
/// for hexadecimal literals and for literals too long to work out here.
pub(crate) fn exact(text: &str) -> Option<bool> {
    let lower = text.to_ascii_lowercase().replace('_', "");
    if lower.starts_with("0x") {
        return None;
    }
    let float = lower.ends_with('f');
    let body = lower.trim_end_matches(['f', 'd']);
    let (mantissa, exponent) = match body.split_once('e') {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (body, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    let mut scale = exponent - i32::try_from(fraction.len()).ok()?;
    if digits.is_empty() {
        return Some(true);
    }
    // value = n * 10^scale
    let mut n: u128 = digits.parse().ok()?;
    while n.is_multiple_of(10) {
        n /= 10;
        scale += 1;
    }
    let bits = if float { 24 } else { 53 };
    let (mut odd, mut twos): (u128, i32) = (n, 0);
    if scale >= 0 {
        for _ in 0..scale {
            odd = odd.checked_mul(10)?;
        }
    } else {
        // n / 10^k is exact in binary only when 5^k divides n.
        for _ in 0..-scale {
            if odd % 5 != 0 {
                return Some(false);
            }
            odd /= 5;
            twos -= 1;
        }
    }
    while odd % 2 == 0 {
        odd /= 2;
        twos += 1;
    }
    let width = 128 - odd.leading_zeros();
    let top = twos + i32::try_from(width).ok()?;
    // The highest power of two below the largest value, and the lowest bit of the smallest.
    let (max, lowest) = if float { (128, -149) } else { (1024, -1074) };
    Some(width <= bits && top <= max && twos >= lowest)
}
