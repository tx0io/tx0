use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Zero-width spaces, soft hyphens and the characters that change the direction of text
    /// cannot be seen in an editor, so two strings that look the same differ, or code reads
    /// differently from how it runs. `\u{...}` escapes make them visible.
    InvisibleCharacter, "invisible-character-in-literal", Recommended, Warning, ["security", "cwe-1007"],
    "a string or character literal holds an invisible or direction-changing character"
}

impl InvisibleCharacter {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if !matches!(token.kind(), STRING | RAW_STRING | CHAR) {
                continue;
            }
            let Some(c) = text(token).chars().find(|c| invisible(*c)) else { continue };
            cx.report(literal, format!("the literal holds the invisible character U+{:04X}", u32::from(c)))
                .note("write it as a `\\u{...}` escape")
                .emit();
        }
    }
}

fn invisible(c: char) -> bool {
    matches!(u32::from(c), 0x00AD | 0x200B | 0x200E | 0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF)
}
