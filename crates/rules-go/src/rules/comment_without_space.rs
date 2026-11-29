use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::comments;

/// `//returns the size`: Go writes a space after the slashes of a comment, and `gofmt`
/// and `go doc` expect it. Without the space, a comment reads like a directive such as
/// `//go:generate`, which tools treat differently.
///
/// Reported are line comments whose first character after `//` is a letter or digit, other
/// than directives: comments that start with a word followed by `:` without a space, as
/// `//go:noinline` or `//nolint:errcheck`, and `//export`, `//extern`, `//line` and
/// `//sys`. The fix inserts a space and is safe.
pub(crate) struct CommentWithoutSpace(RuleInfo);

impl CommentWithoutSpace {
    pub(crate) fn new() -> Self {
        Self(info(
            "comment-without-space",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a comment starts right after the slashes, without a space",
        ))
    }
}

impl Default for CommentWithoutSpace {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a comment body is a directive for a tool rather than prose.
fn directive(body: &[u8]) -> bool {
    let word: Vec<u8> = body
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b == b'-')
        .copied()
        .collect();
    body.get(word.len()) == Some(&b':')
        || matches!(
            word.as_slice(),
            b"export" | b"extern" | b"line" | b"sys" | b"sysnb" | b"nolint" | b"lint"
        )
}

impl Rule for CommentWithoutSpace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let all = comments(cx);
        let mut found = Vec::new();
        for &(start, end, is_directive) in &all.0 {
            let comment = text.get(start as usize..end as usize).unwrap_or_default();
            let Some(body) = comment.strip_prefix(b"//") else { continue };
            if is_directive || !body.first().is_some_and(u8::is_ascii_alphanumeric) || directive(body) {
                continue;
            }
            found.push(start + 2);
        }
        let root = cx.tree().root();
        for at in found {
            let node = crate::syntax::covering_offset(root, at);
            cx.report_span(Span::new(at - 2, at), crate::symbol(node), "the comment has no space after `//`")
                .fix(
                    Applicability::Safe,
                    "insert a space",
                    vec![Edit { span: Span::new(at, at), replacement: " ".to_owned() }],
                )
                .emit();
        }
    }
}
