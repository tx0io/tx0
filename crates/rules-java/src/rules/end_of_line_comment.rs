use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_java::kind::LINE_COMMENT;

/// A comment after code on the same line is cut off when the line is long, moves when the
/// code is reformatted, and is easily left behind when the code changes.
///
/// Reported is a `//` comment that starts on a line after code. Suppression comments of
/// tx0 are left alone.
pub(crate) struct EndOfLineComment(RuleInfo);

impl EndOfLineComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "end-of-line-comment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a line comment follows code on the same line",
        ))
    }
}

impl Default for EndOfLineComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EndOfLineComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let text = tree.text();
        let mut found = Vec::new();
        for piece in tree.trivia() {
            if piece.kind != LINE_COMMENT {
                continue;
            }
            let start = piece.start as usize;
            let line = text[..start].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            if text[line..start].iter().all(|b| *b == b' ' || *b == b'\t') {
                continue;
            }
            let end = text[start..].iter().position(|b| *b == b'\n').map_or(text.len(), |i| start + i);
            let comment = text[start..end].strip_suffix(b"\r").unwrap_or(&text[start..end]);
            if comment.strip_prefix(b"//").unwrap_or(comment).trim_ascii_start().starts_with(b"tx0:") {
                continue;
            }
            let (Ok(from), Ok(to)) = (u32::try_from(start), u32::try_from(start + comment.len())) else {
                continue;
            };
            found.push((Span::new(from, to), tree.token_at_offset(from)));
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this comment stands at the end of a line of code").emit();
        }
    }
}
