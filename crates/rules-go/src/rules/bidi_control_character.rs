use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::covering_offset;

/// A Unicode character that changes the direction of text, such as U+202E RIGHT-TO-LEFT
/// OVERRIDE, inside a comment or a string: editors and review tools display the code
/// around it in a different order than the compiler reads it, so code that looks like a
/// comment can run, or a check can look different from what it does. A string that needs
/// such a character writes it as an escape: a backslash and `u` followed by the code point.
///
/// Reported is every occurrence of U+202A to U+202E and U+2066 to U+2069 in the file.
pub(crate) struct BidiControlCharacter(RuleInfo);

impl BidiControlCharacter {
    pub(crate) fn new() -> Self {
        Self(info(
            "bidi-control-character",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-451"],
            "the source contains a character that reorders how text is displayed, so code reads differently than it runs",
        ))
    }
}

impl Default for BidiControlCharacter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BidiControlCharacter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        // Every character of the ranges starts with the bytes E2 80 or E2 81 in UTF-8.
        if !text.as_bytes().windows(2).any(|w| w[0] == 0xE2 && (w[1] == 0x80 || w[1] == 0x81)) {
            return;
        }
        let root = cx.tree().root();
        let found: Vec<(usize, char)> = text
            .char_indices()
            .filter(|(_, c)| matches!(*c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
            .collect();
        for (at, c) in found {
            let start = u32::try_from(at).unwrap_or(u32::MAX);
            let end = start + u32::try_from(c.len_utf8()).unwrap_or(0);
            let symbol = crate::symbol(covering_offset(root, start));
            cx.report_span(
                Span::new(start, end),
                symbol,
                format!(
                    "the invisible character U+{:04X} changes the order in which text is displayed",
                    u32::from(c)
                ),
            )
            .note("write it as an escape if a string needs it")
            .emit();
        }
    }
}
