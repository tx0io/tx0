use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_java::kind::LINE_COMMENT;
use tx0_rule::{Context, Rule};

use super::info;

/// Code that was commented out instead of deleted rots: it is not compiled or tested, it
/// falls behind the code around it, and readers cannot tell whether it still matters.
/// Version control keeps old code without the clutter.
///
/// A run of `//` comments on consecutive lines is reported, once, when one of its lines
/// reads like a statement: it ends with `;`, `{` or `}` and holds a parenthesis, an `=` or a
/// dot. Comments with a URL are left alone.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "commented-out-code",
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

/// Whether the text of a line comment reads like a Java statement.
fn looks_like_code(body: &str) -> bool {
    if body.contains("://") {
        return false;
    }
    // A trailing comment after the code, as in `// call(); // old`, is not part of it.
    let body = body.split_once("//").map_or(body, |(code, _)| code).trim();
    let ends = body.ends_with(';') || body.ends_with('{') || body.ends_with('}');
    let code_marks = body.contains('(') || body.contains(" = ") || body.contains('.');
    let prose = body.contains("://") || body.starts_with("tx0:") || body.split_whitespace().count() > 12;
    ends && code_marks && !prose && body.len() > 3
}

impl Rule for CommentedOutCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for i in 0..count {
            let token = tree.token(tx0_syntax::TokenId(i));
            let mut in_run = false;
            let mut reported = false;
            for piece in token.leading_trivia() {
                let kind = piece.kind();
                if kind == LINE_COMMENT {
                    if !in_run {
                        in_run = true;
                        reported = false;
                    }
                    let raw = piece.text();
                    let body = &raw[raw.iter().take_while(|b| **b == b'/').count()..];
                    let last = body.iter().rev().find(|b| !b.is_ascii_whitespace());
                    let ends = last.is_some_and(|b| matches!(b, b';' | b'{' | b'}'));
                    if reported || !(ends || body.windows(2).any(|w| w == b"//")) {
                        continue;
                    }
                    let Ok(text) = std::str::from_utf8(piece.text()) else { continue };
                    if looks_like_code(text.trim_start_matches('/')) {
                        let range = piece.text_range();
                        found.push((Span::new(range.start, range.end), token));
                        reported = true;
                    }
                } else if in_run
                    && (piece.text().split(|b| *b == b'\n').nth(2).is_some()
                        || !piece.text().iter().all(u8::is_ascii_whitespace))
                {
                    in_run = false;
                }
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this comment holds code that was switched off").emit();
        }
    }
}
