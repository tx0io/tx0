use tx0_rule::Context;

use super::regex::{Node, any, report_each};

rule! {
    /// `preg_match('/(a|b|c)/', $s)` chooses between single characters, which the class
    /// `[abc]` does more simply and faster: PCRE tests one set instead of trying each
    /// alternative in turn.
    ///
    /// Reported is a choice whose alternatives are all single characters.
    RegexCharAlternation,
    "regex-char-alternation",
    All,
    Warning,
    ["style", "performance"],
    "a choice between single characters in a regular expression is written with | instead of a class",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        any(root, |node, _| matches!(node, Node::Alt(alternatives) if alternatives.iter().all(|a| matches!(a, Node::Char(_)))))
            .then(|| "a choice between single characters; a class such as `[abc]` does the same".to_owned())
    });
}
