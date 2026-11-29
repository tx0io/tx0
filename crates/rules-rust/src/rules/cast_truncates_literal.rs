use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::one_line_cut;
use crate::syntax::*;

declare! {
    /// `300 as u8` is 44 and `-1 as u32` is 4294967295: `as` between integer types keeps the low
    /// bits without a check. A literal that does not fit was meant as something else, and a
    /// suffixed literal such as `300_u8` would not even compile.
    CastTruncatesLiteral, "literal-cast-out-of-range", Default, Warning, ["bug"],
    "an integer literal is cast with `as` to a type too small for it, so the value silently changes"
}

impl CastTruncatesLiteral {
    fn run(cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(value) = cast.first_child() else { continue };
            let Some(ty) = cast.children().nth(1) else { continue };
            let target = path_text(ty);
            let Some((min, max)) = range_of(&target) else { continue };
            let value = unparen(value);
            let (negative, literal) = match value.kind() {
                PREFIX_EXPR if value.first_token().is_some_and(|t| t.kind() == MINUS) => {
                    (true, value.first_child())
                }
                LITERAL => (false, Some(value)),
                _ => continue,
            };
            let Some(literal) = literal else { continue };
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT) else { continue };
            if text(token).chars().any(|c| {
                c.is_ascii_alphabetic()
                    && !text(token).starts_with("0x")
                    && !text(token).starts_with("0b")
                    && !text(token).starts_with("0o")
            }) {
                continue;
            }
            let Some(magnitude) = int_text_value(text(token)) else { continue };
            let Ok(magnitude) = i128::try_from(magnitude) else { continue };
            let n = if negative { -magnitude } else { magnitude };
            // Hexadecimal and binary literals written as bit patterns, such as `0xFFFF_FFFF as i32`,
            // are a deliberate reinterpretation.
            let pattern = text(token).starts_with("0x") || text(token).starts_with("0b");
            if (min..=max).contains(&n) || pattern && n >= 0 && n <= 2 * max + 1 {
                continue;
            }
            cx.report(
                cast,
                format!("`{}` does not fit in `{target}` and changes its value", one_line_cut(cx, value)),
            )
            .emit();
        }
    }
}

/// The range of an integer type of fixed size.
fn range_of(name: &str) -> Option<(i128, i128)> {
    Some(match name {
        "u8" => (0, 0xFF),
        "u16" => (0, 0xFFFF),
        "u32" => (0, 0xFFFF_FFFF),
        "u64" => (0, i128::from(u64::MAX)),
        "i8" => (-0x80, 0x7F),
        "i16" => (-0x8000, 0x7FFF),
        "i32" => (-0x8000_0000, 0x7FFF_FFFF),
        "i64" => (i128::from(i64::MIN), i128::from(i64::MAX)),
        _ => return None,
    })
}
