use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;

/// Counts the lines of the file on which code starts. A long file usually holds several
/// concerns that would be easier to find and change apart. The maximum is the parameter `max`,
/// 1000 by default.
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-file",
            Tier::Strict,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
            &[("max", 1000, "the most lines of code a file may have")],
        ))
    }
}

impl Default for FileLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        // No more lines can hold code than the text has lines; counting its line breaks is
        // cheaper than walking the tokens.
        #[allow(clippy::naive_bytecount, reason = "no crates; the compiler vectorizes this count")]
        let breaks = cx.text().as_bytes().iter().filter(|b| **b == b'\n').count();
        if breaks < max {
            return;
        }
        let root = cx.tree().root();
        let lines = code_lines(cx.text(), root);
        if lines <= max {
            return;
        }
        let first = root.children().next().unwrap_or(root);
        cx.report(first, format!("the file has {lines} lines of code, more than {max}"))
            .note("split it by concern")
            .emit();
    }
}

/// The number of lines of a node that hold code: lines on which a token starts.
fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let bytes = text.as_bytes();
    let mut lines = 0;
    let mut previous: Option<usize> = None;
    for token in node.tokens() {
        let start = token.text_range().start as usize;
        if token.text_range().is_empty() {
            continue;
        }
        if previous.is_none_or(|p| bytes[p..start].contains(&b'\n')) {
            lines += 1;
        }
        previous = Some(start);
    }
    lines
}
