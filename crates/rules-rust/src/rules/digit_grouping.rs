use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `1_000_00` looks like a hundred thousand but is a hundred thousand only if one reads the
    /// digits; groups of equal size, `100_000`, are read at a glance.
    DigitGrouping, "inconsistent-digit-grouping", Strict, Warning, ["style"],
    "the underscores of a number literal split its digits into groups of different sizes"
}

impl DigitGrouping {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT || t.kind() == FLOAT) else {
                continue;
            };
            let raw = text(token);
            if raw.starts_with("0x") || raw.starts_with("0b") || raw.starts_with("0o") {
                continue;
            }
            let digits: &str = raw
                .split(|c: char| c == '.' || c == 'e' || c == 'E' || c.is_ascii_alphabetic())
                .next()
                .unwrap_or("");
            let groups: Vec<&str> = digits.split('_').filter(|g| !g.is_empty()).collect();
            if groups.len() < 2 {
                continue;
            }
            let size = groups[1].len();
            if groups[1..].iter().all(|g| g.len() == size) && groups[0].len() <= size {
                continue;
            }
            cx.report(literal, format!("the digit groups of `{raw}` have different sizes")).emit();
        }
    }
}
