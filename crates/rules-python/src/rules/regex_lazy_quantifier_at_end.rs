use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// A lazy `*?`, `??` or `{m,n}?` takes the fewest repetitions that let the whole pattern match;
/// at the very end of a pattern used with `search` or `match` that is its minimum, so `a.*?`
/// matches just `a`. The quantifier was meant greedy, or something should follow it.
pub(crate) struct RegexLazyQuantifierAtEnd(RuleInfo);

impl RegexLazyQuantifierAtEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-lazy-quantifier-at-end",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pattern ends with a lazy quantifier, which then matches as little as possible, usually nothing",
        ))
    }
}

impl Default for RegexLazyQuantifierAtEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexLazyQuantifierAtEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose
                || matches!(
                    pattern.function,
                    "re.fullmatch" | "re.sub" | "re.subn" | "re.split" | "re.findall" | "re.finditer"
                )
            {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let last = match &tree {
                Node::Concat(items) => items.last(),
                other => Some(other),
            };
            if matches!(last, Some(Node::Repeat(_, q)) if q.lazy && q.max != Some(q.min)) {
                cx.report(pattern.literal, "a lazy quantifier at the end of the pattern matches its minimum")
                    .emit();
            }
        }
    }
}
