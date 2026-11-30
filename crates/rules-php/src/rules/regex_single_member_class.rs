use tx0_rule::Context;

use super::regex::{Item, Node, report_each, walk};

rule! {
    /// `preg_match('/[a]b/', $s)`: `[a]` matches the same as `a`, so the brackets only make
    /// the pattern longer to read. Classes of a single metacharacter or space, as `[.]`,
    /// `[$]` or `[ ]`, are a common way to escape it or make it visible and are left alone.
    ///
    /// Reported is a class that is not negated and holds a single letter or digit.
    RegexSingleMemberClass,
    "regex-single-member-class",
    All,
    Warning,
    ["style"],
    "a bracket expression in a pattern contains just one letter or digit",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        let mut single = None;
        walk(root, &mut |node, _| {
            if let Node::Class(false, list, false) = node
                && let [Item::Char(c)] = list.as_slice()
                && c.is_alphanumeric()
            {
                single = Some(*c);
            }
        });
        single.map(|c| format!("`[{c}]` matches the same as `{c}`"))
    });
}
