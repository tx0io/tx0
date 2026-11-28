use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `0xDeadBeef` is harder to read and to search for than `0xDEADBEEF` or `0xdeadbeef`.
    MixedCaseHex, "mixed-case-hex-literal", Strict, Warning, ["style"],
    "a hexadecimal literal mixes upper- and lowercase digits"
}

impl MixedCaseHex {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT) else { continue };
            let raw = text(token);
            let Some(digits) = raw.strip_prefix("0x") else { continue };
            let digits: String = digits.chars().take_while(char::is_ascii_hexdigit).collect();
            let upper = digits.chars().any(|c| c.is_ascii_uppercase());
            let lower = digits.chars().any(|c| c.is_ascii_lowercase());
            if upper && lower {
                cx.report(literal, format!("`{raw}` mixes upper- and lowercase digits")).emit();
            }
        }
    }
}
