use tx0_c::kind::{BLOCK_COMMENT, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// `/* step one /* step two */`: block comments do not nest, so the inner `/*` is plain
/// text and the first `*/` ends both. Code meant to be switched off between an inner and
/// an outer comment end is compiled, or the outer `*/` is left dangling.
///
/// An inner `/*` counts at the start of a line of the comment or after a space, so that
/// paths and patterns such as `dir/*.c` are not taken for comments.
pub(crate) struct CommentOpensInsideComment(RuleInfo);

impl CommentOpensInsideComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "comment-opens-inside-comment",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a block comment holds another `/*`, which does not start a nested comment",
        ))
    }
}

impl Default for CommentOpensInsideComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentOpensInsideComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let mut found = Vec::new();
        for token in unit.tokens() {
            for piece in token.leading_trivia() {
                if piece.kind() != BLOCK_COMMENT {
                    continue;
                }
                let text = piece.text();
                let start = piece.text_range().start;
                let Some(at) = inner_opening(text) else { continue };
                let at = u32::try_from(at).unwrap_or(u32::MAX);
                found.push((Span::new(start + at, start + at + 2), token));
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this `/*` is inside a comment and does not start another one")
                .note("block comments do not nest: the first `*/` ends the comment")
                .emit();
        }
    }
}

/// The offset of a `/*` inside a block comment that stands at the start of a line or after
/// a space and is not followed by `/`.
fn inner_opening(comment: &[u8]) -> Option<usize> {
    let body = comment.get(2..comment.len().checked_sub(2)?)?;
    (0..body.len().saturating_sub(1)).find_map(|i| {
        let opens = body[i] == b'/' && body[i + 1] == b'*';
        let before = if i == 0 { b' ' } else { body[i - 1] };
        let after = body.get(i + 2).copied().unwrap_or(b' ');
        (opens && matches!(before, b' ' | b'\t' | b'\n') && !matches!(after, b'/' | b'*' | b'.'))
            .then_some(i + 2)
    })
}
