use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;

/// `// TODO: handle retries`: such comments record known gaps, and they tend to stay long
/// after the context that explains them is gone. Listing them keeps them visible, so they
/// can be done, turned into tracked issues, or removed.
///
/// A comment is reported when one of the words `TODO`, `FIXME`, `XXX` or `HACK`, in upper
/// case, starts it or follows a space, and is followed by a colon, a parenthesis, a space
/// or the end of the comment.
pub(crate) struct TaskComment(RuleInfo);

impl TaskComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks work still to be done with `TODO`, `FIXME`, `XXX` or `HACK`",
        ))
    }
}

impl Default for TaskComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // A marker in a comment is also a marker in the text: only comments that hold one of
        // these places are read.
        let text = cx.text();
        let mut places: Vec<u32> = MARKERS
            .iter()
            .flat_map(|word| text.match_indices(word))
            .map(|(at, _)| u32::try_from(at).unwrap_or(u32::MAX))
            .collect();
        if places.is_empty() {
            return;
        }
        places.sort_unstable();
        let tree = cx.tree();
        let root = tree.root();
        let mut found = Vec::new();
        for token in root.tokens() {
            for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
                let range = piece.text_range();
                let first = places.partition_point(|&at| at < range.start);
                if places.get(first).is_none_or(|&at| at >= range.end) {
                    continue;
                }
                let text = piece.text();
                if let Some(word) = marker(text) {
                    found.push((piece.text_range(), word));
                }
            }
        }
        for (range, word) in found {
            let symbol = crate::symbol(covering(root, range.start));
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                format!("`{word}` marks work still to be done"),
            )
            .emit();
        }
    }
}

/// The deepest node whose tokens span a byte offset.
fn covering(root: tx0_syntax::SyntaxNode<'_>, at: u32) -> tx0_syntax::SyntaxNode<'_> {
    let mut node = root;
    while let Some(child) = node.children().find(|c| c.text_range().start <= at && at < c.text_range().end) {
        node = child;
    }
    node
}

const MARKERS: [&str; 4] = ["FIXME", "HACK", "TODO", "XXX"];

/// The marker word in a comment, if it has one.
fn marker(comment: &[u8]) -> Option<&'static str> {
    let body = comment.strip_prefix(b"//").or_else(|| comment.strip_prefix(b"/*")).unwrap_or(comment);
    MARKERS.into_iter().find(|word| {
        let word = word.as_bytes();
        body.windows(word.len()).enumerate().any(|(at, window)| {
            let before = at == 0 || body[at - 1] == b' ' || body[at - 1] == b'\t';
            let after =
                body.get(at + word.len()).is_none_or(|b| matches!(b, b':' | b'(' | b' ' | b'\n' | b'*'));
            window == word && before && after
        })
    })
}
