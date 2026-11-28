use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::{TokenId, TriviaClass};

use super::info;

/// A comment with `TODO`, `FIXME` or `XXX` marks work that was left for later. Listing
/// them keeps them from being forgotten.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks unfinished work with TODO, FIXME or XXX",
        ))
    }
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        for i in 0..tree.tokens().len() {
            let token = tree.token(TokenId(u32::try_from(i).unwrap_or(u32::MAX)));
            for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
                let text = String::from_utf8_lossy(piece.text());
                let marker = ["TODO", "FIXME", "XXX"].into_iter().find(|m| {
                    text.match_indices(m).any(|(at, _)| {
                        let before = text[..at].chars().next_back();
                        let after = text[at + m.len()..].chars().next();
                        !before.is_some_and(char::is_alphanumeric)
                            && !after.is_some_and(char::is_alphanumeric)
                    })
                });
                if let Some(marker) = marker {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), token.parent(), marker));
                }
            }
        }
        for (span, owner, marker) in found {
            let symbol = crate::symbol(owner);
            cx.report_span(span, symbol, format!("this comment marks unfinished work with {marker}")).emit();
        }
    }
}
