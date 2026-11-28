use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CHAR_LITERAL, LITERAL, STRING_LITERAL, TEXT_BLOCK};

/// A tab, a non-breaking space, a zero-width space or a character that reverses the
/// direction of text cannot be told apart from a plain space, or seen at all, in the source.
/// Written as an escape, `\t` or `\u00A0`, it is visible.
///
/// Reported is a string or character literal that holds a control character, U+00A0,
/// U+200B to U+200F, U+2028, U+2029, U+202A to U+202E, U+2060 to U+2064, U+2066 to U+2069 or
/// U+FEFF. In text blocks tabs are left alone.
pub(crate) struct InvisibleCharInLiteral(RuleInfo);

impl InvisibleCharInLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "invisible-char-in-literal",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a string or character literal holds a control character, an invisible space or a direction override as is, rather than as an escape",
        ))
    }
}

impl Default for InvisibleCharInLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvisibleCharInLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            let kind = token.kind();
            if ![STRING_LITERAL, CHAR_LITERAL, TEXT_BLOCK].contains(&kind) {
                continue;
            }
            let raw = token.text();
            let block = kind == TEXT_BLOCK;
            let suspicious = raw.iter().any(|&b| {
                (b < 0x20 && !(block && matches!(b, b'\t' | b'\n' | b'\r'))) || b == 0x7f || b >= 0xc2
            });
            if !suspicious {
                continue;
            }
            let Ok(text) = std::str::from_utf8(raw) else { continue };
            if let Some(c) = text.chars().find(|c| invisible(*c, block)) {
                found.push((literal, c));
            }
        }
        for (literal, c) in found {
            cx.report(literal, format!("this literal holds the invisible character U+{:04X}", u32::from(c)))
                .emit();
        }
    }
}

/// Whether a character cannot be seen, or seen apart from a space, in source code.
fn invisible(c: char, in_text_block: bool) -> bool {
    match c {
        '\t' | '\n' | '\r' => !in_text_block,
        '\u{0}'..='\u{1f}'
        | '\u{7f}'
        | '\u{a0}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{2069}'
        | '\u{feff}' => true,
        _ => false,
    }
}
