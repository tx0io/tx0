use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// In `(jpg|png|jpg)` the second `jpg` is never tried with success, as the first one already
/// matched the same text. It is usually a typo for a different alternative.
pub(crate) struct RegexDuplicateAlternative(RuleInfo);

impl RegexDuplicateAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-duplicate-alternative",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern lists the same alternative twice in one choice, so the second can never be what matches",
        ))
    }
}

impl Default for RegexDuplicateAlternative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexDuplicateAlternative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let duplicate = tree.walk().into_iter().any(|node| {
                let Node::Alt(alternatives) = node else { return false };
                alternatives.iter().enumerate().any(|(at, a)| {
                    alternatives[at + 1..].contains(a)
                        && !matches!(a, Node::Concat(items) if items.is_empty())
                })
            });
            if duplicate {
                cx.report(pattern.literal, "this pattern offers the same alternative twice").emit();
            }
        }
    }
}
