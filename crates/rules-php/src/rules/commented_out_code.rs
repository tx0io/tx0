use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_php::kind::{DOC_COMMENT, LINE_COMMENT};
use tx0_rule::{Context, Rule};
use tx0_syntax::{TokenId, TriviaClass};

use super::info;

/// Code in comments, such as `// $total = compute($items);`, is dead text that drifts
/// out of date; version control keeps old code better. A run of line comments counts as
/// code when it parses as PHP statements and looks like code, with a `;`, or a `{` or
/// `}` at the end, and a variable or call in it.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "commented-out-code",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment holds code that was turned off",
        ))
    }
}

fn looks_like_code(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 6 || !(trimmed.contains(';') || trimmed.ends_with('{') || trimmed.ends_with('}')) {
        return false;
    }
    if !(trimmed.contains('$') || trimmed.contains("();") || trimmed.contains("->")) {
        return false;
    }
    let tree = tx0_php::parse(format!("<?php {trimmed}\n").as_bytes());
    tree.errors().is_empty()
}

impl Rule for CommentedOutCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        for i in 0..tree.tokens().len() {
            let token = tree.token(TokenId(u32::try_from(i).unwrap_or(u32::MAX)));
            for piece in token
                .leading_trivia()
                .filter(|p| p.class() == TriviaClass::Comment && p.kind() != DOC_COMMENT)
            {
                if piece.kind() != LINE_COMMENT {
                    continue;
                }
                let text = String::from_utf8_lossy(piece.text());
                let body = text.trim_start_matches('/').trim_start_matches('#');
                if looks_like_code(body) {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), token.parent()));
                }
            }
        }
        for (span, owner) in found {
            let symbol = crate::symbol(owner);
            cx.report_span(span, symbol, "this comment holds code")
                .note("remove it; version control keeps the history")
                .emit();
        }
    }
}
