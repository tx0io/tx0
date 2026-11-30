use tx0_rule::Context;

use super::regex::{Node, any, report_each};

rule! {
    /// `preg_match('/\.(png|jpg|png)$/', $name)` lists `png` twice. The second copy can
    /// never be the alternative that matches, since the first one is tried before it; it is
    /// usually a typo for another value that is now missing.
    ///
    /// Reported is an alternative that is the same as an earlier one of the same choice.
    RegexDuplicateAlternative,
    "regex-duplicate-alternative",
    Recommended,
    Warning,
    ["bug"],
    "an alternative of a regular expression repeats an earlier one, so it can never be the one that matches",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, _| {
            matches!(node, Node::Alt(alternatives)
                if alternatives.iter().enumerate().any(|(i, a)| alternatives[..i].contains(a)))
        })
        .then(|| "an alternative of this regular expression repeats an earlier one".to_owned())
    });
}
