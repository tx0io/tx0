use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, TEXT_BLOCK};

/// Text blocks are for strings of several lines. One that holds a single line adds two
/// lines of delimiters and a line break at its end that the reader has to notice.
///
/// Reported is a text block whose content, apart from a final line break, has no line
/// break.
pub(crate) struct SingleLineTextBlock(RuleInfo);

impl SingleLineTextBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-line-text-block",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a text block holds a single line, which a plain string literal says more simply",
        ))
    }
}

impl Default for SingleLineTextBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleLineTextBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == TEXT_BLOCK) else { continue };
            let Some(content) = text_block_content(token.text()) else { continue };
            let content = content.trim_ascii_end();
            if !content.contains(&b'\n') && !content.ends_with(b"\\") {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this text block holds a single line").emit();
        }
    }
}

/// The content of a text block: the text between the line break after the opening
/// delimiter and the closing delimiter.
pub(crate) fn text_block_content(text: &[u8]) -> Option<&[u8]> {
    let inner = text.strip_prefix(b"\"\"\"")?.strip_suffix(b"\"\"\"")?;
    let start = inner.iter().position(|b| *b == b'\n')? + 1;
    Some(&inner[start..])
}
