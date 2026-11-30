use tx0_rule::Context;

use super::regex::{Node, any, report_each};

rule! {
    /// `preg_match('/jpg|png|/', $name)` has an empty alternative, which matches the empty
    /// string anywhere, so the call matches every subject. `a||b` in a group has one too,
    /// and makes the group optional by accident. Groups that end in an empty alternative,
    /// such as `(s|)`, a common way to write an optional part, are left alone.
    ///
    /// Reported is an empty alternative of the whole pattern, and an empty alternative
    /// between two others in a group.
    RegexEmptyAlternative,
    "regex-empty-alternative",
    Recommended,
    Warning,
    ["bug"],
    "an alternative of a regular expression is empty, so the choice also matches nothing at all",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        if let Node::Alt(alternatives) = root
            && alternatives.contains(&Node::Empty)
        {
            return Some("an empty alternative lets this pattern match any subject".to_owned());
        }
        any(root, |node, _| {
            let Node::Alt(alternatives) = node else { return false };
            let n = alternatives.len();
            n > 2 && alternatives[1..n - 1].contains(&Node::Empty)
        })
        .then(|| "an empty alternative between two others makes this choice optional".to_owned())
    });
}
