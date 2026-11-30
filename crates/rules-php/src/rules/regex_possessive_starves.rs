use tx0_rule::Context;

use super::regex::{Mode, Node, any, items, matches_char, report_each};

rule! {
    /// `preg_match('/".*+"/', $s)` never matches: a possessive quantifier takes as much as
    /// it can and gives nothing back, so `.*+` eats the closing quote too and the pattern
    /// fails there. A possessive quantifier is only safe when what follows cannot match what
    /// it repeats.
    ///
    /// Reported is an unbounded possessive quantifier on a single character, class or `.`,
    /// followed directly by a character that it also matches, unless the pattern ignores
    /// case.
    RegexPossessiveStarves,
    "regex-possessive-starves",
    Recommended,
    Error,
    ["bug"],
    "a possessive quantifier takes the characters that the next part of the regular expression needs, so it never matches",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.has('i') {
            return None;
        }
        let dot_all = site.has('s');
        any(root, |node, _| {
            items(node).windows(2).any(|pair| match (&pair[0], &pair[1]) {
                (Node::Repeat(body, _, None, Mode::Possessive), Node::Char(c)) => {
                    (dot_all && **body == Node::Any) || matches_char(body, *c) == Some(true)
                }
                _ => false,
            })
        })
        .then(|| {
            "a possessive quantifier takes the character that follows it, so this never matches".to_owned()
        })
    });
}
