use tx0_rule::Context;

use super::regex::{Group, Node, any, report_each};

rule! {
    /// `preg_match('/(?:abc)d/', $s)` groups `abc` without capturing it, repeating it or
    /// limiting a choice, so the group changes nothing and only makes the pattern longer.
    ///
    /// Reported is a non-capturing group that is not under a quantifier and whose body is
    /// not a choice of alternatives.
    RegexRedundantGroup,
    "regex-redundant-group",
    All,
    Warning,
    ["style"],
    "a non-capturing group of a regular expression neither holds a choice nor is repeated, so it changes nothing",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, path| {
            matches!(node, Node::Group(Group::NonCapturing, body) if !matches!(**body, Node::Alt(_)))
                && !matches!(path.last(), Some(Node::Repeat(..)))
        })
        .then(|| "a non-capturing group here changes nothing".to_owned())
    });
}
