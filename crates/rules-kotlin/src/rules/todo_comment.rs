use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// `// TODO` and `// FIXME` record work that was postponed. Listing them keeps them from being
/// forgotten.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks work left to do with `TODO` or `FIXME`",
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
        let mut found = Vec::new();
        for token in tree.root().tokens() {
            for piece in token.leading_trivia() {
                if piece.class() != tx0_syntax::TriviaClass::Comment {
                    continue;
                }
                let comment = std::str::from_utf8(piece.text()).unwrap_or("");
                let marker = ["TODO", "FIXME"].into_iter().find(|m| {
                    comment.match_indices(m).any(|(at, _)| {
                        let before = comment[..at].chars().next_back();
                        let after = comment[at + m.len()..].chars().next();
                        before.is_none_or(|c| !c.is_alphanumeric())
                            && after.is_none_or(|c| !c.is_alphanumeric())
                    })
                });
                if let Some(marker) = marker {
                    let range = piece.text_range();
                    found.push((range, marker, crate::symbol(token.parent())));
                }
            }
        }
        for (range, marker, symbol) in found {
            cx.report_span(Span::new(range.start, range.end), symbol, format!("`{marker}` comment")).emit();
        }
    }
}
