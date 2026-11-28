use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// In C, `"\033[1m"` starts with the escape character. Rust has no octal escapes: `\0` is
    /// NUL and `33` are two more characters. `\x1b` is the escape that was meant.
    OctalLikeEscape, "escape-zero-then-digit", Default, Warning, ["bug"],
    "a string has `\\0` followed by a digit, which Rust reads as a NUL character and a digit, not as an octal escape"
}

impl OctalLikeEscape {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if !matches!(token.kind(), STRING | BYTE_STRING | C_STRING) {
                continue;
            }
            let raw = text(token);
            let bytes = raw.as_bytes();
            let mut i = 0;
            let mut found = false;
            while i + 2 < bytes.len() {
                if bytes[i] == b'\\' {
                    if bytes[i + 1] == b'0' && bytes[i + 2].is_ascii_digit() {
                        found = true;
                        break;
                    }
                    i += 2;
                    continue;
                }
                i += 1;
            }
            if found {
                cx.report(literal, "`\\0` followed by a digit is NUL and a digit, not an octal escape")
                    .note("write the character with `\\x` or `\\u{...}`")
                    .emit();
            }
        }
    }
}
