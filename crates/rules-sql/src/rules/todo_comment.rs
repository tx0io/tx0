use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::{TokenId, TriviaClass};

use super::info;

/// A comment that marks work left to do: `TODO`, `FIXME`, `XXX` or `HACK`. Tracking it as
/// an issue keeps it from being forgotten in the code.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks work left to do",
        ))
    }
}

impl Default for TodoComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut found = Vec::new();
        for id in 0..count {
            for piece in tree.token(TokenId(id)).leading_trivia() {
                if piece.class() != TriviaClass::Comment {
                    continue;
                }
                let text = String::from_utf8_lossy(piece.text());
                let marker = ["TODO", "FIXME", "XXX", "HACK"].into_iter().find(|m| {
                    text.match_indices(m).any(|(i, _)| {
                        let before = text[..i].chars().last();
                        let after = text[i + m.len()..].chars().next();
                        before.is_none_or(|c| !c.is_alphanumeric())
                            && after.is_none_or(|c| !c.is_alphanumeric())
                    })
                });
                if let Some(marker) = marker {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), marker));
                }
            }
        }
        for (span, marker) in found {
            cx.report_span(span, String::new(), format!("`{marker}` comment: track the work as an issue"))
                .emit();
        }
    }
}
