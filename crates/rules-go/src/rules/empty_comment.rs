use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{comments, covering_offset};

/// `/* */` or `/**/`: a block comment with nothing but blanks in it says nothing, and is
/// usually left over from text that was removed. Empty line comments, `//` on their own,
/// are common as paragraph breaks inside a comment and are left alone.
///
/// Reported are block comments whose body is empty or only whitespace and `*`.
pub(crate) struct EmptyComment(RuleInfo);

impl EmptyComment {
    pub(crate) fn new() -> Self {
        Self(info("empty-comment", Tier::All, Level::Warning, &["style"], "a block comment has no text"))
    }
}

impl Default for EmptyComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let root = cx.tree().root();
        let comments = comments(cx);
        for &(start, end, _) in &comments.0 {
            let comment = text.get(start as usize..end as usize).unwrap_or_default();
            let Some(body) = comment.strip_prefix(b"/*").and_then(|c| c.strip_suffix(b"*/")) else {
                continue;
            };
            if !body.iter().all(|b| b.is_ascii_whitespace() || *b == b'*') {
                continue;
            }
            let symbol = crate::symbol(covering_offset(root, start));
            cx.report_span(Span::new(start, end), symbol, "this comment is empty").emit();
        }
    }
}
