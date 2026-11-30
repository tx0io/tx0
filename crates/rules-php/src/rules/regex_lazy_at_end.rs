use tx0_rule::Context;

use super::regex::{Group, Mode, Node, items, report_each};

rule! {
    /// `preg_match('/id=(.*?)/', $url, $m)` always captures an empty string: a reluctant
    /// quantifier matches as few characters as it can, and at the end of a pattern nothing
    /// forces it to match more. `preg_replace('/<!--.*?/', '', $html)` likewise removes
    /// only `<!--`. The pattern needs something after the quantifier, such as `&` or `-->`,
    /// or a greedy quantifier.
    ///
    /// Reported is a pattern that ends, possibly inside groups, in a reluctant quantifier
    /// with a lower bound of 0. Patterns with the `U` modifier, which swaps greedy and
    /// reluctant, are left alone.
    RegexLazyAtEnd,
    "regex-lazy-at-end",
    Recommended,
    Warning,
    ["bug"],
    "a regular expression ends in a reluctant quantifier, which then matches as little as possible: nothing",
}

/// The last part of a pattern, inside the groups it ends in.
fn last(node: &Node) -> Option<&Node> {
    let mut current = items(node).last()?;
    while let Node::Group(Group::Capturing(..) | Group::NonCapturing, body) = current {
        current = items(body).last()?;
    }
    Some(current)
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.has('U') {
            return None;
        }
        matches!(last(root), Some(Node::Repeat(_, 0, _, Mode::Reluctant)))
            .then(|| "the reluctant quantifier at the end of this pattern matches nothing".to_owned())
    });
}
