use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;

/// `TODO`, `FIXME` and `XXX` comments mark work that was left for later. Reported, they
/// show up in the list of findings, where they can be planned instead of forgotten.
///
/// A marker counts when it is a word of its own in upper case, followed by nothing, a colon,
/// a space or a parenthesis, as in `// TODO(ana): ...`.
pub(crate) struct TaskComment(RuleInfo);

impl TaskComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks work left to do with `TODO`, `FIXME` or `XXX`",
        ))
    }
}

impl Default for TaskComment {
    fn default() -> Self {
        Self::new()
    }
}

/// The first task marker in a comment, and where it starts.
fn marker(text: &str) -> Option<(usize, &'static str)> {
    let bytes = text.as_bytes();
    // The words in the order they are looked for, so that a comment with several reports the
    // same one as before: the first of them that occurs on its own.
    ["TODO", "FIXME", "XXX"].into_iter().find_map(|word| {
        let first = word.as_bytes()[0];
        (0..bytes.len())
            .filter(|&at| bytes[at] == first && bytes[at..].starts_with(word.as_bytes()))
            .find_map(|at| {
                let before = text[..at].chars().next_back();
                let after = text[at + word.len()..].chars().next();
                let alone_before = before.is_none_or(|c| !c.is_alphanumeric() && c != '_');
                let alone_after = after.is_none_or(|c| {
                    matches!(c, ':' | ' ' | '(' | '\t' | '\n' | '\r' | '*' | '-' | '.' | ',')
                });
                (alone_before && alone_after).then_some((at, word))
            })
    })
}

impl Rule for TaskComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for i in 0..count {
            let token = tree.token(tx0_syntax::TokenId(i));
            for piece in token.leading_trivia() {
                if piece.class() != TriviaClass::Comment {
                    continue;
                }
                let raw = piece.text();
                if !raw.windows(3).any(|w| matches!(w, b"TOD" | b"FIX" | b"XXX")) {
                    continue;
                }
                let Ok(text) = std::str::from_utf8(raw) else { continue };
                let Some((at, word)) = marker(text) else { continue };
                let start = piece.text_range().start + u32::try_from(at).unwrap_or(0);
                let line_end = text[at..].find('\n').map_or(text.len(), |n| at + n);
                let end = piece.text_range().start + u32::try_from(line_end).unwrap_or(0);
                found.push((Span::new(start, end), word, token));
            }
        }
        for (span, word, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, format!("`{word}` marks work left to do")).emit();
        }
    }
}
