use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_ELEMENT, JSX_FRAGMENT};

use super::info;
use crate::jsx::text_tokens;
use crate::syntax::token_span;

/// `<div>// TODO: remove</div>`: between JSX tags, `//` and `/* */` are not comments but
/// text, and are rendered on the page. A comment in JSX is written `{/* ... */}`.
///
/// Reported are pieces of JSX text that consist of one `//` line or of one `/* ... */`
/// block. Longer text that only contains such a line, as code samples in prose do, is
/// left alone. Files with syntax errors
/// and files marked `@flow`, whose type syntax can read as JSX, are skipped.
pub(crate) struct CommentInJsxText(RuleInfo);

impl CommentInJsxText {
    pub(crate) fn new() -> Self {
        Self(info(
            "comment-in-jsx-text",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "text between JSX tags starts with `//` or `/*` and is rendered instead of being a comment",
        ))
    }
}

impl Default for CommentInJsxText {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentInJsxText {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() || crate::syntax::flow_file(cx.text()) {
            return;
        }
        for kind in [JSX_ELEMENT, JSX_FRAGMENT] {
            for element in cx.nodes_of(kind) {
                for text in text_tokens(element) {
                    let content = text.text().trim_ascii();
                    let commented = (content.starts_with(b"//") && !content.contains(&b'\n'))
                        || (content.starts_with(b"/*") && content.ends_with(b"*/"));
                    if commented {
                        cx.report_span(
                            token_span(text),
                            crate::symbol(element),
                            "this text is rendered; a comment in JSX is written `{/* ... */}`",
                        )
                        .emit();
                    }
                }
            }
        }
    }
}
