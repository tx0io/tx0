use tx0_rule::Context;

use super::regex::{Item, Node, any, report_each};

rule! {
    /// `preg_match('/^[0-9]{1,}$/', $s)`: `[0-9]`, `{0,1}`, `{1,}` and `{0,}` say what
    /// `\d`, `?`, `+` and `*` say, in more characters to read. (Without the `u` modifier
    /// `\d` matches the ASCII digits only, just as `[0-9]` does.)
    ///
    /// Reported is a regular expression with one of these.
    RegexVerboseConstruct,
    "regex-long-form-shorthand",
    All,
    Warning,
    ["style"],
    "a regular expression spells out a class or quantifier that has a short form, such as `{0,1}` for `?`",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        let digits = !site.unicode()
            && any(
                root,
                |node, _| matches!(node, Node::Class(false, items, false) if items.as_slice() == [Item::Range('0', '9')]),
            );
        let quantifier = |from: u32, to: Option<u32>| {
            any(root, |node, _| matches!(node, Node::Repeat(_, a, b, _) if *a == from && *b == to))
        };
        let message = if digits {
            "`[0-9]` is `\\d`"
        } else if quantifier(0, Some(1)) && site.body.contains("{0,1}") {
            "`{0,1}` is `?`"
        } else if quantifier(1, None) && site.body.contains("{1,}") {
            "`{1,}` is `+`"
        } else if quantifier(0, None) && site.body.contains("{0,}") {
            "`{0,}` is `*`"
        } else {
            return None;
        };
        Some(format!("{message} written the long way"))
    });
}
