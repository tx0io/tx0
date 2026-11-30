use tx0_rule::Context;

use super::regex::{Node, any, nullable, report_each};

rule! {
    /// `preg_match('/(a*)*b/', $s)` and `(x?)+` repeat a part that can match the empty
    /// string. The outer repetition adds nothing that its body does not already match, and
    /// makes PCRE try the empty match again and again; it usually means a `*` or `?` slipped
    /// into the body.
    ///
    /// Reported is an unbounded repetition whose body can match the empty string but holds
    /// something that matches characters.
    RegexEmptyRepeat,
    "regex-empty-repeat",
    Recommended,
    Warning,
    ["bug"],
    "an unbounded repetition in a regular expression repeats a part that can match nothing",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, _| {
            let Node::Repeat(body, _, None, _) = node else { return false };
            nullable(body)
                && any(body, |inner, _| {
                    matches!(inner, Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_))
                })
        })
        .then(|| "a repetition repeats a part that can match nothing".to_owned())
    });
}
