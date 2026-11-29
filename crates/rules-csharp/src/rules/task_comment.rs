use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::INACTIVE;
use tx0_rule::{Context, Rule};
use tx0_syntax::{TokenId, TriviaClass};

use super::info;

/// Markers of unfinished work tend to stay: listing them keeps them visible until they are
/// done or turned into issues.
pub(crate) struct TaskComment(RuleInfo);

impl TaskComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks unfinished work with `TODO`, `FIXME` or `HACK`",
        ))
    }
}

impl Default for TaskComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !["TODO", "FIXME", "HACK"].iter().any(|m| cx.text_has(m)) {
            return;
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        for index in 0..tree.tokens().len() {
            let token = tree.token(TokenId(u32::try_from(index).unwrap_or(u32::MAX)));
            for piece in token.leading_trivia() {
                if piece.class() != TriviaClass::Comment || piece.kind() == INACTIVE {
                    continue;
                }
                let text = String::from_utf8_lossy(piece.text());
                let body = text.trim_start_matches(['/', '*', ' ', '\t']);
                if let Some(marker) = ["TODO", "FIXME", "HACK"].into_iter().find(|m| {
                    body.starts_with(m) && !body[m.len()..].starts_with(|c: char| c.is_ascii_alphanumeric())
                }) {
                    let range = piece.text_range();
                    found.push((
                        range,
                        marker,
                        crate::symbol(tree.root().token_parent(token.id()).unwrap_or(tree.root())),
                    ));
                }
            }
        }
        for (range, marker, symbol) in found {
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("`{marker}` marks unfinished work"),
            )
            .emit();
        }
    }
}
