use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `10000000` takes counting to read; `10_000_000` does not. Decimal literals of more than
    /// six digits and hexadecimal ones of more than eight are reported.
    UnreadableLiteral, "long-literal-without-separators", Strict, Warning, ["style"],
    "a long integer literal has no `_` separators, so its magnitude is hard to read"
}

impl UnreadableLiteral {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT) else { continue };
            let raw = text(token);
            if raw.contains('_') {
                continue;
            }
            let (digits, limit) = match raw.strip_prefix("0x") {
                Some(hex) => (hex.chars().take_while(char::is_ascii_hexdigit).count(), 8),
                None if raw.starts_with("0b") || raw.starts_with("0o") => continue,
                None => (raw.chars().take_while(char::is_ascii_digit).count(), 6),
            };
            if digits > limit {
                cx.report(literal, format!("`{raw}` is easier to read with `_` separators")).emit();
            }
        }
    }
}
