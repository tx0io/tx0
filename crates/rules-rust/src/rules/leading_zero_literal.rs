use tx0_rule::Context;
use tx0_rust::kind::{INT, LITERAL};

use crate::syntax::text;

declare! {
    /// `0755` is seven hundred fifty-five in Rust, not the octal number it is in C, Python 2
    /// and file permissions: Rust writes octal as `0o755`. A decimal literal with a leading
    /// zero is either a mistaken octal or misleading.
    LeadingZeroLiteral, "leading-zero-literal", Recommended, Warning, ["bug"],
    "a decimal integer literal starts with a zero"
}

impl LeadingZeroLiteral {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            let raw = text(token);
            if token.kind() != INT || !raw.starts_with('0') || raw.len() < 2 {
                continue;
            }
            let digits: String =
                raw.chars().take_while(|c| c.is_ascii_digit() || *c == '_').filter(|c| *c != '_').collect();
            if digits.len() < 2 || digits.bytes().all(|b| b == b'0') {
                continue;
            }
            let octal = digits.bytes().all(|b| b < b'8');
            let note = if octal {
                format!(
                    "write `0o{}` for an octal number, or drop the leading zeros",
                    digits.trim_start_matches('0')
                )
            } else {
                "drop the leading zeros".to_owned()
            };
            cx.report(literal, format!("`{raw}` is decimal, not octal")).note(note).emit();
        }
    }
}
