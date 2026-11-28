use tx0_c::kind::{LINE_COMMENT, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// `// see C:\path\` followed by `count++;`: a backslash at the end of a line joins the
/// next line to it before comments are removed, so the next line is part of the comment
/// and is never compiled.
///
/// The rule reports only when the joined line holds something other than another `//`
/// comment, which loses nothing.
pub(crate) struct LineCommentContinued(RuleInfo);

impl LineCommentContinued {
    pub(crate) fn new() -> Self {
        Self(info(
            "line-comment-continued",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `//` comment ends in a backslash, which makes the next line part of the comment",
        ))
    }
}

impl Default for LineCommentContinued {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LineCommentContinued {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let mut found = Vec::new();
        for token in unit.tokens() {
            for piece in token.leading_trivia() {
                if piece.kind() != LINE_COMMENT {
                    continue;
                }
                let Some(end) = swallowed(piece.text()) else { continue };
                let start = piece.text_range().start;
                found.push((Span::new(start, start + u32::try_from(end).unwrap_or(0)), token));
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this comment ends in a backslash, so the next line is part of it")
                .note("the next line is not compiled; remove the backslash or end the comment with another character")
                .emit();
        }
    }
}

/// The length of the first line of a comment that a backslash joins to a next line holding
/// anything but another `//` comment.
fn swallowed(comment: &[u8]) -> Option<usize> {
    let mut lines = comment.split(|&b| b == b'\n');
    let first = lines.next()?;
    let first_trimmed = first.strip_suffix(b"\r").unwrap_or(first);
    if !first_trimmed.ends_with(b"\\") {
        return None;
    }
    let next = lines.next()?;
    let next = next.trim_ascii();
    (!next.is_empty() && !next.starts_with(b"//") && next != b"\\").then_some(first_trimmed.len())
}
