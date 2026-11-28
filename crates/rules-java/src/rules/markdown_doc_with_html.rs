use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_java::kind::LINE_COMMENT;

/// Documentation comments written with `///` are Markdown. `<p>`, `<code>`, `<pre>` and
/// `{@code}` there are leftovers of the HTML style and render inconsistently next to the
/// Markdown around them.
///
/// Reported is a `///` comment line holding `<p>`, `<code>`, `<pre>`, `<b>`, `<i>`, `<ul>`,
/// `<li>` or `{@code`.
pub(crate) struct MarkdownDocWithHtml(RuleInfo);

impl MarkdownDocWithHtml {
    pub(crate) fn new() -> Self {
        Self(info(
            "markdown-doc-with-html",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a Markdown documentation comment uses HTML tags or `{@code}` where Markdown has its own syntax",
        ))
    }
}

impl Default for MarkdownDocWithHtml {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MarkdownDocWithHtml {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("///") {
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
                if !raw.starts_with(b"///") || raw.starts_with(b"////") {
                    continue;
                }
                let lower = raw.to_ascii_lowercase();
                let tags: [&[u8]; 8] =
                    [b"<p>", b"<code>", b"<pre>", b"<b>", b"<i>", b"<ul>", b"<li>", b"{@code"];
                if tags.iter().any(|t| lower.windows(t.len()).any(|w| w == *t)) {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), token));
                }
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "this Markdown comment uses HTML or Javadoc tags").emit();
        }
    }
}
