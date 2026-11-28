use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `'a' as u8` is the byte literal `b'a'`. The cast also silently truncates characters
    /// outside ASCII, which a byte literal refuses to compile.
    CharAsU8, "char-literal-cast-to-byte", Strict, Warning, ["style"],
    "a character literal is cast to `u8`, where a byte literal says the same"
}

impl CharAsU8 {
    fn run(cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(value) = cast.first_child() else { continue };
            let Some(ty) = cast.children().nth(1) else { continue };
            if path_text(ty) != "u8" || value.kind() != LITERAL {
                continue;
            }
            let Some(token) = value.first_token().filter(|t| t.kind() == CHAR) else { continue };
            let literal = text(token);
            if !literal.is_ascii() {
                continue;
            }
            cx.report(cast, format!("`{literal} as u8` is the byte literal `b{literal}`"))
                .fix(
                    tx0_diagnostics::Applicability::Safe,
                    "use a byte literal",
                    vec![tx0_rule::replace(cast, format!("b{literal}"))],
                )
                .emit();
        }
    }
}
