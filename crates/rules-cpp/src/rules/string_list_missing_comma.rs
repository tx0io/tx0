use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{INITIALIZER_LIST, LITERAL, STRING_CONCAT, STRING_LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `{ "red", "green" "blue", "white" }`: adjacent string literals are joined into one, so
/// a missing comma in a list of strings makes one element of two and the list one shorter
/// than it looks.
///
/// The list must hold at least four strings and nothing else, exactly one of them written
/// as two literals on separate lines, as the elements around it are. A string split on
/// purpose usually shows it: the first part ends with a space, an escape such as `\n` or a
/// separator such as `/`, the second starts with a space, or a comment follows the
/// first part on its line. Such splits are left alone.
pub(crate) struct StringListMissingComma(RuleInfo);

impl StringListMissingComma {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-list-missing-comma",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two string literals in a list of strings are joined into one element, probably for want of a comma",
        ))
    }
}

impl Default for StringListMissingComma {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringListMissingComma {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INITIALIZER_LIST])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        for list in cx.nodes_of(INITIALIZER_LIST) {
            let items: Vec<SyntaxNode<'_>> = list.children().collect();
            if items.len() < 4 || !items.iter().all(|i| string(*i)) {
                continue;
            }
            let joined: Vec<SyntaxNode<'_>> =
                items.iter().copied().filter(|i| i.kind() == STRING_CONCAT).collect();
            let [concat] = joined.as_slice() else { continue };
            let parts: Vec<_> = concat.tokens().collect();
            let [first, second] = parts.as_slice() else { continue };
            if !parts.iter().all(|t| t.kind() == STRING_LITERAL) {
                continue;
            }
            let between = text
                .get(first.text_range().end as usize..second.text_range().start as usize)
                .unwrap_or_default();
            // A comment after the first part, on its line, tells of a split on purpose.
            let same_line = between.split('\n').next().unwrap_or_default();
            if !between.contains('\n') || same_line.contains('/') || continued(first.text(), second.text()) {
                continue;
            }
            let range = second.text_range();
            let symbol = crate::symbol(*concat);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                "this string is joined to the one before it into one element of the list",
            )
            .note("adjacent string literals are concatenated; a comma between them makes two elements")
            .emit();
        }
    }
}

fn string(node: SyntaxNode<'_>) -> bool {
    node.kind() == STRING_CONCAT
        || (node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == STRING_LITERAL))
}

/// Whether two adjacent literals read as one string split on purpose: the first ends with
/// a space, an escape or a separator, or the second starts with a space.
fn continued(first: &[u8], second: &[u8]) -> bool {
    let close = first.iter().rposition(|b| *b == b'"');
    let open = second.iter().position(|b| *b == b'"');
    let (Some(close), Some(open)) = (close, open) else { return true };
    let end = first[..close].last().copied();
    let before_end = close.checked_sub(2).and_then(|i| first.get(i)).copied();
    let start = second.get(open + 1).copied();
    end.is_none_or(|b| b" \t/,;:-([={".contains(&b))
        || before_end == Some(b'\\')
        || start.is_some_and(|b| b == b' ' || b == b'\t')
}
