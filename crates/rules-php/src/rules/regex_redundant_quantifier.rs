use tx0_rule::Context;

use super::regex::{Node, report_each, walk};

rule! {
    /// `preg_match('/a{1}b/', $s)`: `a{1}` matches the same as `a`, and `a{0}` matches
    /// nothing, as if `a` were not there. The first is noise; the second usually a mistake.
    ///
    /// Reported is a quantifier `{1}`, `{1,1}`, `{0}` or `{0,0}`.
    RegexRedundantQuantifier,
    "regex-redundant-quantifier",
    All,
    Warning,
    ["style"],
    "a regular expression has a quantifier {1}, which changes nothing, or {0}, which removes its part",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |_, root| {
        let mut what = None;
        walk(root, &mut |node, _| {
            if let Node::Repeat(_, min, Some(max), _) = node
                && min == max
                && *min <= 1
            {
                what = Some(*min);
            }
        });
        what.map(|count| {
            if count == 1 {
                "the quantifier `{1}` changes nothing"
            } else {
                "the quantifier `{0}` removes the part before it"
            }
            .to_owned()
        })
    });
}
