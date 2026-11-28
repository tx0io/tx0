use tx0_rule::Context;
use tx0_rust::kind::{FLOAT, LITERAL};

use crate::syntax::text;

declare! {
    /// `3.14` for π and `2.718` for e lose precision that `std::f64::consts` keeps for free,
    /// and a reader has to recognise the number. A literal that matches the start of a
    /// well-known constant to at least three decimals is reported.
    ApproximateConstant, "approximate-constant", Recommended, Warning, ["bug"],
    "a float literal approximates a constant that `std::f64::consts` provides"
}

/// Constants and their digits.
const CONSTANTS: [(&str, &str); 12] = [
    ("PI", "3.14159265358979323846"),
    ("TAU", "6.28318530717958647692"),
    ("E", "2.71828182845904523536"),
    ("SQRT_2", "1.41421356237309504880"),
    ("FRAC_1_SQRT_2", "0.70710678118654752440"),
    ("LN_2", "0.69314718055994530942"),
    ("LN_10", "2.30258509299404568402"),
    ("LOG2_E", "1.44269504088896340736"),
    ("LOG10_E", "0.43429448190325182765"),
    ("FRAC_PI_2", "1.57079632679489661923"),
    ("FRAC_PI_4", "0.78539816339744830962"),
    ("FRAC_1_PI", "0.31830988618379067154"),
];

/// Whether `digits` is the start of `constant`, its last digit possibly rounded up.
fn approximates(digits: &str, constant: &str) -> bool {
    if digits.len() > constant.len() {
        return false;
    }
    if constant.starts_with(digits) {
        return true;
    }
    let (head, last) = digits.split_at(digits.len() - 1);
    let rounded_from = constant.as_bytes()[digits.len() - 1];
    let next = constant.as_bytes().get(digits.len()).copied().unwrap_or(b'0');
    constant.starts_with(head) && last.as_bytes()[0] == rounded_from + 1 && next >= b'5'
}

impl ApproximateConstant {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() != FLOAT {
                continue;
            }
            let raw = text(token).replace('_', "");
            let digits = raw.trim_end_matches("f64").trim_end_matches("f32");
            let Some((_, decimals)) = digits.split_once('.') else { continue };
            if decimals.len() < 3 || !decimals.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Some((name, _)) = CONSTANTS.iter().find(|(_, value)| approximates(digits, value)) {
                cx.report(literal, format!("`{digits}` approximates `{name}`"))
                    .note(format!("`std::f64::consts::{name}` has the full precision"))
                    .emit();
            }
        }
    }
}
