use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_java::kind::LINE_COMMENT;

/// `//` starts a comment and `///` a documentation comment in Markdown; a comment that
/// starts with more slashes than either is one of the two written carelessly, and tools
/// that look for documentation comments treat it inconsistently.
///
/// Reported is a `//` comment that starts with four or five slashes followed by text. Lines
/// of slashes and banners that end in slashes are left alone.
pub(crate) struct SlashRunComment(RuleInfo);

impl SlashRunComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "slash-run-comment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a line comment starts with four or five slashes followed by text",
        ))
    }
}

impl Default for SlashRunComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SlashRunComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("////") {
            return;
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for i in 0..count {
            let token = tree.token(tx0_syntax::TokenId(i));
            for piece in token.leading_trivia() {
                if piece.kind() != LINE_COMMENT {
                    continue;
                }
                let raw = piece.text();
                let slashes = raw.iter().take_while(|b| **b == b'/').count();
                if (4..=5).contains(&slashes)
                    && !raw.ends_with(b"/")
                    && raw[slashes..].iter().any(|b| !b.is_ascii_whitespace() && *b != b'/')
                {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), token));
                }
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this comment starts with more slashes than a comment needs").emit();
        }
    }
}
