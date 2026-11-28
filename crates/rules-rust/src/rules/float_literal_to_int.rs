use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `2.5 as u32` is 2. A literal with a fraction that is cast away was either meant to be an
    /// integer or meant to be rounded.
    FloatLiteralToInt, "float-literal-cast-to-integer", Recommended, Warning, ["bug"],
    "a float literal with a fraction is cast to an integer type, which drops the fraction"
}

impl FloatLiteralToInt {
    fn run(cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(value) = cast.first_child().map(unparen) else { continue };
            let Some(ty) = cast.children().nth(1) else { continue };
            let target = path_text(ty);
            if !matches!(
                target.as_str(),
                "u8" | "u16"
                    | "u32"
                    | "u64"
                    | "u128"
                    | "usize"
                    | "i8"
                    | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "isize"
            ) {
                continue;
            }
            let Some(token) = value.first_token().filter(|t| t.kind() == FLOAT && value.kind() == LITERAL)
            else {
                continue;
            };
            let raw = text(token).trim_end_matches("f64").trim_end_matches("f32").trim_end_matches('_');
            let Ok(number) = raw.replace('_', "").parse::<f64>() else { continue };
            if number.fract() != 0.0 {
                cx.report(cast, format!("`{raw} as {target}` drops the fraction")).emit();
            }
        }
    }
}
