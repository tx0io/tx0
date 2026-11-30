use tx0_rule::Context;

use super::regex::{Node, any, consumes, items, matches_char, report_each};

rule! {
    /// `preg_match('/a^b/', $s)` can never match: `^` matches at the start of the subject,
    /// where no `a` can come before it. Likewise `$` matches only at the end, or before a
    /// final newline, so `$b` never matches, and `\A` and `\z` mark the very start and end.
    /// With the `m` modifier `^` and `$` also match at line breaks, and are left alone.
    ///
    /// Reported is `^` or `\A` after something that always consumes a character, and `$`,
    /// `\Z` or `\z` before something that always consumes a character other than a line
    /// break, within one sequence of the pattern.
    RegexUnmatchableAnchor,
    "regex-unmatchable-anchor",
    Recommended,
    Error,
    ["bug"],
    "a ^ or $ in a regular expression stands where it can never match, so the pattern never matches",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        let multiline = site.has('m');
        any(root, |node, _| {
            if !matches!(node, Node::Seq(_)) {
                return false;
            }
            let list = items(node);
            list.iter().enumerate().any(|(i, item)| {
                let Node::Anchor(anchor) = item else { return false };
                let before = list[..i].iter().any(consumes);
                let after_any = list[i + 1..].iter().any(consumes);
                let after_text = list[i + 1..].iter().any(|n| {
                    consumes(n)
                        && matches_char(n, '\n') == Some(false)
                        && matches_char(n, '\r') == Some(false)
                });
                match anchor {
                    '^' => before && !multiline,
                    'A' => before,
                    '$' => after_text && !multiline,
                    'Z' => after_text,
                    'z' => after_any,
                    _ => false,
                }
            })
        })
        .then(|| "an anchor of this regular expression stands where it can never match".to_owned())
    });
}
