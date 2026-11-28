use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// An `f64` holds about 17 significant decimal digits and an `f32` about 9. Digits beyond
    /// that suggest a precision the value does not have.
    ExcessiveFloatPrecision, "float-literal-too-precise", Strict, Warning, ["style"],
    "a float literal has more digits than its type can hold, so the extra ones are lost"
}

impl ExcessiveFloatPrecision {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == FLOAT) else { continue };
            let raw = text(token);
            let limit = if raw.ends_with("f32") { 9 } else { 17 };
            let mantissa = raw.split(['e', 'E']).next().unwrap_or(raw);
            let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
            let significant = digits.trim_start_matches('0').len();
            if significant > limit {
                cx.report(
                    literal,
                    format!("`{raw}` has {significant} significant digits; its type keeps about {limit}"),
                )
                .emit();
            }
        }
    }
}
