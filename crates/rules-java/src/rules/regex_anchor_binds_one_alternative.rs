use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, items, sites};
use crate::scope::Scopes;

/// `^yes|no$` reads as `(^yes)|(no$)`: `|` binds more loosely than anything else, so the
/// `^` belongs to the first alternative only and the `$` to the last. A string that
/// contains `no` anywhere before its end, or starts with `yes`, matches. The anchors were
/// meant for the whole choice, as in `^(yes|no)$`.
///
/// Reported is a pattern whose top level is a choice of alternatives, when the first one
/// starts with `^` or the last one ends with `$` but not all of them do.
pub(crate) struct RegexAnchorBindsOneAlternative(RuleInfo);

impl RegexAnchorBindsOneAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-anchor-binds-one-alternative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a ^ or $ in a regular expression applies only to the first or last alternative, not to all of them",
        ))
    }
}

impl Default for RegexAnchorBindsOneAlternative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexAnchorBindsOneAlternative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let Node::Alt(alternatives) = root else { continue };
            let starts = |a: &Node| items(a).first() == Some(&Node::Anchor('^'));
            let ends = |a: &Node| items(a).last() == Some(&Node::Anchor('$'));
            let first = alternatives.first().is_some_and(starts) && !alternatives.iter().all(starts);
            let last = alternatives.last().is_some_and(ends) && !alternatives.iter().all(ends);
            if first || last {
                let anchor = if first { "`^`" } else { "`$`" };
                found.push((
                    site.node,
                    format!("{anchor} applies to one alternative only, since `|` binds more loosely"),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
