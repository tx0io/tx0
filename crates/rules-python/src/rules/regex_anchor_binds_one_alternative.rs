use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// `|` binds more loosely than anything else, so `^cat|dog$` means "`cat` at the start, or `dog`
/// at the end", not "exactly `cat` or `dog`". Grouping the alternatives, as in `^(?:cat|dog)$`,
/// gives the anchors to all of them.
pub(crate) struct RegexAnchorBindsOneAlternative(RuleInfo);

impl RegexAnchorBindsOneAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-anchor-binds-one-alternative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pattern starts with `^` or ends with `$` around several alternatives, but the anchor applies only to the first or last of them",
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
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(Node::Alt(alternatives)) = parse(&pattern.value) else { continue };
            let starts = |n: &Node| match n {
                Node::Concat(items) => matches!(items.first(), Some(Node::Anchor('^' | 'A'))),
                Node::Anchor('^' | 'A') => true,
                _ => false,
            };
            let ends = |n: &Node| match n {
                Node::Concat(items) => matches!(items.last(), Some(Node::Anchor('$' | 'Z' | 'z'))),
                Node::Anchor('$' | 'Z' | 'z') => true,
                _ => false,
            };
            let (Some(first), Some(last)) = (alternatives.first(), alternatives.last()) else { continue };
            let lopsided_start = starts(first) && !alternatives.iter().all(starts);
            let lopsided_end = ends(last) && !alternatives.iter().all(ends);
            if lopsided_start && lopsided_end {
                cx.report(pattern.literal, "the anchors apply only to the first and the last alternative")
                    .emit();
            }
        }
    }
}
