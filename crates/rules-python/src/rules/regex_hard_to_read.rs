use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

/// Each group, alternative, class and quantifier is something a reader has to keep in mind;
/// past a point a pattern is easier to get wrong than to read. Splitting it, building it from
/// named parts, or using `re.VERBOSE` with comments helps. The limit is the parameter `max`
/// (default 20).
pub(crate) struct RegexHardToRead(RuleInfo);

impl RegexHardToRead {
    pub(crate) fn new() -> Self {
        Self(super::info_with(
            "regex-hard-to-read",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a regular expression has more groups, alternatives, classes and quantifiers than the configured limit",
            &[(
                "max",
                ParamValue::Integer(20),
                "how many groups, alternatives, classes and quantifiers a pattern may have",
            )],
        ))
    }
}

impl Default for RegexHardToRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexHardToRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for pattern in patterns(cx) {
            let Some(tree) = parse(&pattern.value) else { continue };
            let count = tree
                .walk()
                .into_iter()
                .map(|n| match n {
                    Node::Alt(alternatives) => alternatives.len() - 1,
                    Node::Group(..) | Node::Repeat(..) => 1,
                    Node::Set(s) if s.starts_with('[') => 1,
                    _ => 0,
                })
                .sum::<usize>();
            if count > limit {
                cx.report(
                    pattern.literal,
                    format!("this pattern has {count} parts to follow, more than {limit}"),
                )
                .emit();
            }
        }
    }
}
