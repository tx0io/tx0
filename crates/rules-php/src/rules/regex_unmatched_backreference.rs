use tx0_rule::Context;

use super::regex::{Group, Node, any, report_each};

rule! {
    /// `preg_match('/(a)\2/', $s)` refers to a second group that does not exist, and
    /// `/\1(a)/` to a group that has not matched yet when the reference is reached. PCRE
    /// rejects the first pattern, so the call warns and returns `false`; the second never
    /// matches.
    ///
    /// Reported is a numbered back reference to a group that the pattern does not have, and
    /// one to a group that is not opened before it, when the reference is not inside a
    /// repetition, where a later round could have set the group.
    RegexUnmatchedBackreference,
    "regex-unmatched-backreference",
    Recommended,
    Error,
    ["bug"],
    "a pattern refers back to a capture that does not exist yet at that point",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        let mut groups = 0;
        any(root, |node, _| {
            if let Node::Group(Group::Capturing(number, _), _) = node {
                groups = groups.max(*number);
            }
            false
        });
        let mut bad = None;
        any(root, |node, path| {
            if let Node::Backref(number, before) = node
                && number > before
                && (*number > groups || !path.iter().any(|p| matches!(p, Node::Repeat(..))))
            {
                bad = Some(*number);
                return true;
            }
            false
        });
        bad.map(|number| {
            format!("`\\{number}` refers to a group that is not defined before it, so it never matches")
        })
    });
}
