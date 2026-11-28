use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{LITERAL, STRING};
use tx0_rule::{Context, Rule};

use super::info;

/// `if name == "admin"` where the literal holds a zero-width space after `admin`, which
/// no editor shows, the comparison fails for the name everyone reads. Characters such as
/// the zero-width space, joiner and non-joiner, the word joiner and the byte order mark
/// are written as escapes, such as `\u200b`, when they are meant.
///
/// Reported are string literals that contain U+200B, U+200C, U+200D, U+2060 or U+FEFF
/// as raw characters, or a control character other than tab, line feed and carriage
/// return.
pub(crate) struct InvisibleCharacterInString(RuleInfo);

impl InvisibleCharacterInString {
    pub(crate) fn new() -> Self {
        Self(info(
            "invisible-character-in-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a string literal contains a character that is invisible in the source",
        ))
    }
}

impl Default for InvisibleCharacterInString {
    fn default() -> Self {
        Self::new()
    }
}

/// The first invisible character of a literal, as its code point.
fn invisible(text: &str) -> Option<char> {
    text.chars().find(|&c| {
        matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}')
            || (c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
    })
}

impl Rule for InvisibleCharacterInString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        let quick = text.bytes().any(|b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r'))
            || text.contains('\u{200B}')
            || text.contains('\u{200C}')
            || text.contains('\u{200D}')
            || text.contains('\u{2060}')
            || text.contains('\u{FEFF}');
        if !quick {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            let Ok(value) = std::str::from_utf8(token.text()) else { continue };
            if let Some(c) = invisible(value) {
                cx.report(
                    literal,
                    format!("the string contains the invisible character U+{:04X}", u32::from(c)),
                )
                .note("write it as an escape if it is meant")
                .emit();
            }
        }
    }
}
