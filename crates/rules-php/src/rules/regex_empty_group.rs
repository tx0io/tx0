use tx0_rule::Context;

use super::regex::{Group, Node, any, report_each};

rule! {
    /// `preg_match('/foo()bar/', $s)` and `(?:)` contain a group with nothing in it, which
    /// matches the empty string and does nothing else. It is usually left over from an
    /// edit, or what belonged in it went missing.
    ///
    /// Reported is a capturing, non-capturing, atomic or flag group with an empty body.
    RegexEmptyGroup,
    "regex-empty-group",
    Strict,
    Warning,
    ["smell"],
    "a group of a regular expression is empty, so it matches nothing",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, _| {
            matches!(node, Node::Group(kind, body)
                if **body == Node::Empty && !matches!(kind, Group::Lookahead(_) | Group::Lookbehind(_)))
        })
        .then(|| "this regular expression has an empty group".to_owned())
    });
}
