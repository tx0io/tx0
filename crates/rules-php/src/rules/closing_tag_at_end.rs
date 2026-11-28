use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CLOSE_TAG, EMPTY_STMT, INLINE_HTML_STMT, OPEN_TAG, SOURCE_FILE};
use tx0_rule::{Context, Rule};

use super::info;

/// A file of only PHP code that ends with `?>`: any whitespace after the tag is sent as
/// output, which breaks later `header` calls and downloads. Files of pure code are best
/// left without the closing tag. Templates that mix HTML and code are left alone.
pub(crate) struct ClosingTagAtEnd(RuleInfo);

impl ClosingTagAtEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "closing-tag-at-end",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a file of only PHP code ends with a closing tag",
        ))
    }
}

impl Rule for ClosingTagAtEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let root = cx.tree().root();
        if root.kind() != SOURCE_FILE {
            return;
        }
        let stmts: Vec<_> = root.children().collect();
        let Some(first) = stmts.first() else { return };
        let starts_with_tag =
            first.kind() == INLINE_HTML_STMT && first.first_token().is_some_and(|t| t.kind() == OPEN_TAG);
        let html_inside = stmts[1..].iter().any(|s| s.kind() == INLINE_HTML_STMT);
        if !starts_with_tag || html_inside {
            return;
        }
        let Some(last) = stmts.last() else { return };
        let closing = last.kind() == EMPTY_STMT && last.first_token().is_some_and(|t| t.kind() == CLOSE_TAG)
            || last.last_token().is_some_and(|t| t.kind() == CLOSE_TAG);
        if !closing {
            return;
        }
        let Some(tag) = last.last_token().map(tx0_syntax::SyntaxToken::parent) else { return };
        cx.report(tag, "the file ends with a closing tag")
            .note("output after it breaks headers; leave the tag out")
            .emit();
    }
}
