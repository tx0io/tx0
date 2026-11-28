use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, parse, patterns};

/// A lazy quantifier such as `*?` or `+?` matches as few characters as the rest of the
/// pattern allows. At the end of a pattern nothing follows, so `*?` matches the empty
/// string and `+?` one character, which is rarely what was written for.
///
/// Reported are patterns whose last alternative ends with a lazy quantifier, outside groups.
pub(crate) struct LazyQuantifierAtEnd(RuleInfo);

impl LazyQuantifierAtEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "lazy-quantifier-at-end",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern ends with a lazy quantifier, which matches as little as it can and therefore almost nothing",
        ))
    }
}

impl Default for LazyQuantifierAtEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LazyQuantifierAtEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let lazy_end = parsed.iter().any(|alternative| {
                alternative.last().is_some_and(|node| {
                    matches!(node.kind, Kind::Quantified { .. })
                        && found
                            .text
                            .get(node.start..node.end)
                            .is_some_and(|q| q.len() >= 2 && q.ends_with('?'))
                })
            });
            if lazy_end {
                cx.report(
                    cx.tree().node(found.node),
                    "this pattern ends with a lazy quantifier, which matches as little as possible",
                )
                .emit();
            }
        }
    }
}
