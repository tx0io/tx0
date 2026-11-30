use tx0_rule::Context;

use super::regex::{Item, Node, any, report_each};

rule! {
    /// `preg_replace('/[äöü]/', '', $s)` without the `u` modifier works on bytes, not on
    /// characters: each of these letters is two bytes in UTF-8, and the class matches any
    /// one of those bytes on its own. The call removes half of other characters too and
    /// leaves broken UTF-8 behind. In the same way `/é+/` repeats only the last byte of the
    /// letter. With `u`, PCRE reads the pattern and the subject as UTF-8.
    ///
    /// Reported is a pattern without `u` that has a character outside ASCII, written as
    /// itself, in a class or directly under a quantifier.
    RegexMultibyteWithoutUtf,
    "regex-multibyte-without-utf",
    Recommended,
    Warning,
    ["bug"],
    "a regular expression without the u modifier puts a multibyte character in a class or under a quantifier, so it works on single bytes",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.unicode() {
            return None;
        }
        let mut found = None;
        any(root, |node, _| {
            let c = match node {
                Node::Class(_, items, _) => items.iter().find_map(|item| match item {
                    Item::Char(c) => (!c.is_ascii()).then_some(*c),
                    Item::Range(a, b) => [*a, *b].into_iter().find(|c| !c.is_ascii()),
                    Item::Set(_) => None,
                }),
                Node::Repeat(body, ..) => match **body {
                    Node::Char(c) if !c.is_ascii() => Some(c),
                    _ => None,
                },
                _ => None,
            };
            // Only a character written as itself is several bytes: without `u`, `\x{e9}` is
            // one byte. U+FFFD stands for bytes of a file that is not UTF-8.
            let c = c.filter(|&c| c != '\u{fffd}' && site.body.contains(c));
            found = found.or(c);
            c.is_some()
        });
        found.map(|c| {
            format!(
                "`{c}` is several bytes, and without the `u` modifier the pattern matches them one by one"
            )
        })
    });
}
