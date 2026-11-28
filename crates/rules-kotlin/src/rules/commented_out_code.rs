use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;

/// Code in comments is not compiled, so it goes stale while it waits; version control keeps
/// old code better. A run of line comments is reported once when one of its lines ends like
/// a Kotlin statement or starts with a declaration keyword.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-in-comment",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a comment holds code that was switched off",
        ))
    }
}

impl Default for CommentedOutCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentedOutCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        for token in tree.root().tokens() {
            let mut run_reported = false;
            let mut previous_was_comment = false;
            for piece in token.leading_trivia() {
                match piece.kind() {
                    LINE_COMMENT => {
                        let text = std::str::from_utf8(piece.text()).unwrap_or("");
                        if !previous_was_comment {
                            run_reported = false;
                        }
                        previous_was_comment = true;
                        if !run_reported && looks_like_code(text) {
                            found.push(piece.text_range());
                            run_reported = true;
                        }
                    }
                    WHITESPACE => {
                        if piece.text().iter().skip_while(|b| **b != b'\n').skip(1).any(|b| *b == b'\n') {
                            previous_was_comment = false;
                        }
                    }
                    _ => previous_was_comment = false,
                }
            }
        }
        for range in found {
            let token = tree.token_at_offset(range.start);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(token.parent()),
                "this comment holds code",
            )
            .note("remove it; version control keeps the old code")
            .emit();
        }
    }
}

/// Whether a line comment reads like a line of Kotlin.
fn looks_like_code(comment: &str) -> bool {
    let body = comment.trim_start_matches('/').trim();
    if body.is_empty() || body.contains("TODO") || body.starts_with("http") || body.contains("://") {
        return false;
    }
    let words: Vec<&str> = body.split_whitespace().collect();
    let declaration = matches!(words.first(), Some(&("val" | "var" | "fun" | "import" | "return")))
        && words.len() >= 2
        && (body.contains('=') || body.contains('(') || words[0] == "import");
    let statement = (body.ends_with(')') || body.ends_with(");") || body.ends_with('{'))
        && body.contains('(')
        && !body.contains(". ")
        && !body.starts_with('(')
        && words.len() <= 8
        && body.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    declaration || statement
}
