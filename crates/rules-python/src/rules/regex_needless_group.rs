use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Group, Node, parse};

use super::info;

/// `(?:abc)` without a following quantifier and without `|` inside matches exactly what `abc`
/// does; the parentheses only add noise.
pub(crate) struct RegexNeedlessGroup(RuleInfo);

impl RegexNeedlessGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-needless-group",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a non-capturing group of a pattern has no quantifier and no alternatives, so it groups nothing",
        ))
    }
}

impl Default for RegexNeedlessGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNeedlessGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("(?:") {
            return;
        }
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let repeated: Vec<*const Node> = tree
                .walk()
                .into_iter()
                .filter_map(|n| match n {
                    Node::Repeat(inner, _) => Some(std::ptr::from_ref::<Node>(inner.as_ref())),
                    _ => None,
                })
                .collect();
            let needless = tree.walk().into_iter().any(|n| {
                matches!(n, Node::Group(Group::NonCapturing, inner) if !matches!(inner.as_ref(), Node::Alt(_)))
                    && !repeated.contains(&std::ptr::from_ref::<Node>(n))
            });
            if needless {
                cx.report(pattern.literal, "a non-capturing group without quantifier or `|` changes nothing")
                    .emit();
            }
        }
    }
}
