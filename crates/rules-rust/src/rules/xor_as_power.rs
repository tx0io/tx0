use tx0_rule::Context;
use tx0_rust::kind::{BIN_EXPR, INT, LITERAL};
use tx0_syntax::SyntaxNode;

use crate::syntax::{int_text_value, operation, text};

declare! {
    /// `2 ^ 8` is 10, not 256: `^` is exclusive or in Rust, and there is no power operator.
    /// Written with a literal 2 or 10 on the left and a decimal literal on the right, it
    /// is almost always meant as a power, as `1 << 8`, `2u32.pow(8)` or `10_u64.pow(3)`.
    XorAsPower, "xor-as-power", Default, Warning, ["bug"],
    "`2 ^ n` or `10 ^ n` is written, which is exclusive or and not a power"
}

/// The decimal value of an unsuffixed integer literal written in decimal.
fn decimal(expr: SyntaxNode<'_>) -> Option<u128> {
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token()?;
    let raw = text(token);
    if token.kind() != INT || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    int_text_value(raw)
}

impl XorAsPower {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "^" {
                continue;
            }
            let (Some(base), Some(exponent)) = (decimal(op.left), decimal(op.right)) else { continue };
            if !(base == 2 || base == 10) {
                continue;
            }
            let value = base ^ exponent;
            let note = if base == 2 {
                format!("for a power of two, write `1 << {exponent}`")
            } else {
                format!("for a power of ten, write `10u64.pow({exponent})`")
            };
            cx.report(expr, format!("`{base} ^ {exponent}` is exclusive or, which gives {value}"))
                .note(note)
                .emit();
        }
    }
}
