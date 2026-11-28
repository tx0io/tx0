use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{CHAR_LITERAL, LITERAL, STRING_LITERAL, TEXT_BLOCK};

/// `"\u0041"` is `"A"` written so that nobody can read it. Java turns Unicode escapes into
/// characters before anything else, so the escape buys nothing for a printable ASCII
/// character.
///
/// Reported is a literal with a Unicode escape of a character from space to `~`, other than
/// the quotes and the backslash, which would end or change the literal. The fix writes the
/// characters.
pub(crate) struct EscapedPrintableChar(RuleInfo);

impl EscapedPrintableChar {
    pub(crate) fn new() -> Self {
        Self(info(
            "escaped-printable-char",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a string or character literal spells a printable ASCII character as a Unicode escape",
        ))
    }
}

impl Default for EscapedPrintableChar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EscapedPrintableChar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if ![STRING_LITERAL, CHAR_LITERAL, TEXT_BLOCK].contains(&token.kind())
                || !token.text().contains(&b'\\')
            {
                continue;
            }
            let escapes = printable_escapes(token.text());
            if !escapes.is_empty() {
                found.push((literal, token.text_range().start, escapes));
            }
        }
        for (literal, start, escapes) in found {
            let edits = escapes
                .iter()
                .map(|&(at, len, c)| Edit {
                    span: Span::new(start + at, start + at + len),
                    replacement: c.to_string(),
                })
                .collect();
            cx.report(literal, "this literal spells a printable character as a Unicode escape")
                .fix(Applicability::Safe, "write the characters", edits)
                .emit();
        }
    }
}

/// The Unicode escapes of printable ASCII characters in a literal: offset, length and the
/// character. A backslash counts as the start of an escape only after an even number of
/// backslashes, as Java reads them.
fn printable_escapes(text: &[u8]) -> Vec<(u32, u32, char)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] != b'\\' {
            i += 1;
            continue;
        }
        let run = text[i..].iter().take_while(|b| **b == b'\\').count();
        let at = i + run - 1;
        i += run;
        if run % 2 == 0 || text.get(i) != Some(&b'u') {
            continue;
        }
        let us = text[i..].iter().take_while(|b| **b == b'u').count();
        let Some(hex) = text.get(i + us..i + us + 4) else { continue };
        let Ok(code) = u32::from_str_radix(&String::from_utf8_lossy(hex), 16) else { continue };
        let end = i + us + 4;
        i = end;
        let Some(c) = char::from_u32(code) else { continue };
        if (' '..='~').contains(&c) && !matches!(c, '"' | '\'' | '\\') {
            let (Ok(at32), Ok(len)) = (u32::try_from(at), u32::try_from(end - at)) else { continue };
            out.push((at32, len, c));
        }
    }
    out
}
