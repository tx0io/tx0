use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Mode, Node, items, sites};
use crate::scope::Scopes;

/// `text.replaceAll("<!--.*?", "")` removes only `<!--`: a reluctant quantifier matches
/// as few characters as it can, and at the end of a pattern nothing forces it to match
/// more, so `.*?` matches nothing. With a search, as in `replaceAll`, `replaceFirst` and
/// `split`, the pattern needs something after the quantifier, such as `-->`.
///
/// Reported is a pattern given to `replaceAll`, `replaceFirst` or `split` that ends in a
/// reluctant quantifier with a lower bound of 0.
pub(crate) struct RegexLazyAtEnd(RuleInfo);

impl RegexLazyAtEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-lazy-at-end",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a regular expression used to search ends in a reluctant quantifier, which then matches as little as possible: nothing",
        ))
    }
}

impl Default for RegexLazyAtEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexLazyAtEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            if !matches!(site.method.as_str(), "replaceAll" | "replaceFirst" | "split") {
                continue;
            }
            if let Some(Node::Repeat(_, 0, _, Mode::Reluctant)) = items(root).last() {
                found.push((
                    site.node,
                    "the reluctant quantifier at the end matches nothing in a search".to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
