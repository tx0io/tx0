use tx0_rule::Context;

use super::regex::{Node, items, report_each};

rule! {
    /// `preg_match('/^yes|no|maybe$/', $answer)` reads as `(^yes)|(no)|(maybe$)`: `|` binds
    /// more loosely than anything else, so the `^` belongs to the first alternative only and
    /// the `$` to the last. Any subject that starts with `yes`, contains `no` or ends with
    /// `maybe` matches. The anchors were meant for the whole choice, as in
    /// `/^(yes|no|maybe)$/`.
    ///
    /// Reported is a pattern whose top level is a choice of alternatives, when the first one
    /// starts with `^` or the last one ends with `$` and no other alternative has an anchor
    /// of its own. Two alternatives anchored at opposite ends, as in `/^\s+|\s+$/`, are the
    /// usual way to match at either end of the subject and are left alone, and so are the
    /// patterns of `preg_replace` and `preg_split`, which often remove a prefix or one of
    /// several other things on purpose, as in `/^0x|[:-]/`.
    RegexAnchorBindsOneAlternative,
    "regex-anchor-binds-one-alternative",
    Strict,
    Warning,
    ["bug"],
    "a ^ or $ in a regular expression applies only to the first or last alternative, not to all of them",
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if !matches!(site.function.as_str(), "preg_match" | "preg_match_all" | "preg_grep") {
            return None;
        }
        let Node::Alt(alternatives) = root else { return None };
        let starts = |a: &Node| items(a).first() == Some(&Node::Anchor('^'));
        let ends = |a: &Node| items(a).last() == Some(&Node::Anchor('$'));
        let n = alternatives.len();
        // An anchor elsewhere shows that the alternatives are anchored one by one, as in
        // `^-|-$|[^a-z]`.
        if alternatives[1..].iter().any(starts) || alternatives[..n - 1].iter().any(ends) {
            return None;
        }
        let first = alternatives.first().is_some_and(starts);
        let last = alternatives.last().is_some_and(ends);
        if n == 2 && first && last {
            return None;
        }
        let anchor = if first {
            "`^`"
        } else if last {
            "`$`"
        } else {
            return None;
        };
        Some(format!("{anchor} applies to one alternative only, since `|` binds more loosely"))
    });
}
