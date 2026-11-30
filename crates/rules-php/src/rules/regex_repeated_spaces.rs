use tx0_rule::Context;

use super::regex::{Node, any, items, report_each};

rule! {
    /// `preg_match('/a   b/', $s)` asks for exactly three spaces, which a reader can hardly
    /// count, and which an editor may change. `/a {3}b/` says the same plainly.
    ///
    /// Reported is a run of two or more literal spaces in a pattern.
    RegexRepeatedSpaces,
    "regex-repeated-spaces",
    All,
    Warning,
    ["style"],
    "a regular expression holds several spaces in a row, which are hard to count",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, _| {
            matches!(node, Node::Seq(_))
                && items(node).windows(2).any(|p| p[0] == Node::Char(' ') && p[1] == Node::Char(' '))
        })
        .then(|| "several spaces in a row; a quantifier such as ` {3}` shows the count".to_owned())
    });
}
