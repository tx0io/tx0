use tx0_rule::Context;

use super::regex::{Group, Node, any, items, report_each};

rule! {
    /// `preg_match('/(?=a)b/', $s)` asks for an `a` at the current position and then
    /// matches a `b` at the same position, which cannot both hold; `(?!a)a` asks for the
    /// opposite of what follows. The lookahead or the character after it is wrong.
    ///
    /// Reported is a positive lookahead whose first character differs from the character
    /// that follows the lookahead, and a negative lookahead of exactly the character that
    /// follows it, unless the pattern ignores case.
    RegexContradictoryLookahead,
    "regex-impossible-lookahead",
    Recommended,
    Error,
    ["bug"],
    "a lookahead in a regular expression contradicts the character that follows it, so the pattern never matches",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.has('i') {
            return None;
        }
        any(root, |node, _| {
            items(node).windows(2).any(|pair| {
                let (Node::Group(Group::Lookahead(negative), body), Node::Char(next)) = (&pair[0], &pair[1])
                else {
                    return false;
                };
                if *negative {
                    **body == Node::Char(*next)
                } else {
                    matches!(items(body).first(), Some(Node::Char(c)) if c != next)
                }
            })
        })
        .then(|| "a lookahead contradicts the character after it, so this never matches".to_owned())
    });
}
