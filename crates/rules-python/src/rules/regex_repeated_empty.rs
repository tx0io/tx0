use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Group, Node, parse};

use super::info;

/// In `(a*)*` or `(b?)+` the group already matches nothing, so the outer `*` or `+` can loop on
/// empty matches; `re` stops such loops, but the pattern does not mean what it seems and
/// spends time on them. Usually one of the quantifiers was not meant.
pub(crate) struct RegexRepeatedEmpty(RuleInfo);

impl RegexRepeatedEmpty {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-repeated-empty",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a quantifier of a pattern repeats a group that can match the empty string, so the repetition adds nothing but work",
        ))
    }
}

impl Default for RegexRepeatedEmpty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexRepeatedEmpty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let empty = tree.walk().into_iter().any(|node| {
                matches!(node, Node::Repeat(inner, q) if q.unbounded() && matches!(inner.as_ref(), Node::Group(g, body) if *g != Group::Look && *g != Group::Other && body.nullable() && !matches!(body.as_ref(), Node::Concat(items) if items.is_empty())))
            });
            if empty {
                cx.report(pattern.literal, "a group that can match nothing is repeated without bound").emit();
            }
        }
    }
}
