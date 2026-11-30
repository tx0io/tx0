use tx0_rule::Context;

use super::regex::{Mode, Node, any, report_each};

rule! {
    /// `preg_match('/"(.*?)"/', $s, $m)` tries to stop after each character and backtracks
    /// to look for the quote; `/"([^"]*)"/` takes every other character in one pass and
    /// says what is matched.
    ///
    /// Reported is `.*?` or `.+?`, possibly in a group, directly followed by a single
    /// character that ends the pattern or its group. Patterns with the `U` modifier are left
    /// alone.
    ReluctantAnyBeforeDelimiter,
    "reluctant-any-before-delimiter",
    Strict,
    Warning,
    ["performance"],
    "a regular expression matches up to a delimiter with a reluctant `.*?`, where a negated class of the delimiter matches without backtracking",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.has('U') {
            return None;
        }
        any(root, |node, _| {
            let Node::Seq(items) = node else { return false };
            // Only at the end of a sequence is the next character the delimiter: before
            // `"\s*:` a negated class would also refuse quotes that the pattern skips.
            items.len() >= 2 && [&items[items.len() - 2..]].into_iter().any(|pair| {
                let first = match &pair[0] {
                    Node::Group(_, inner) => &**inner,
                    other => other,
                };
                matches!((first, &pair[1]), (Node::Repeat(body, _, None, Mode::Reluctant), Node::Char(_)) if **body == Node::Any)
            })
        })
        .then(|| "a negated class of the delimiter would match this without backtracking".to_owned())
    });
}
