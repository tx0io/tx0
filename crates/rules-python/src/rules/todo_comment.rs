use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;

/// `# TODO: handle timeouts`, `# FIXME`: a note about unfinished work. Listing them keeps
/// them from being forgotten; this rule is in the strict tier for projects that want such
/// notes tracked in an issue instead.
///
/// Reported are comments in which `TODO`, `FIXME` or `XXX` stands as a word in capitals.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks unfinished work with `TODO`, `FIXME` or `XXX`",
        ))
    }
}

impl Default for TodoComment {
    fn default() -> Self {
        Self::new()
    }
}

const MARKERS: &[&str] = &["TODO", "FIXME", "XXX"];

/// The marker a comment holds as a word, if any.
fn marker(comment: &str) -> Option<&'static str> {
    comment
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| MARKERS.iter().find(|m| **m == word).copied())
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !MARKERS.iter().any(|m| cx.text().contains(m)) {
            return;
        }
        let root = cx.tree().root();
        let mut found = Vec::new();
        for token in root.tokens() {
            for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
                let text = String::from_utf8_lossy(piece.text());
                if let Some(marker) = marker(&text) {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), marker, token));
                }
            }
        }
        for (span, marker, token) in found {
            cx.report_span(
                span,
                crate::symbol(token.parent()),
                format!("a `{marker}` note marks unfinished work"),
            )
            .emit();
        }
    }
}
