use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, sites, walk};
use crate::scope::Scopes;

/// `(png|jpg|png)` lists `png` twice. The second copy can never be the alternative that
/// matches, since the first one is tried before it; it is usually a typo for another value
/// that is now missing.
///
/// Reported is an alternative that is the same as an earlier one of the same choice.
pub(crate) struct RegexDuplicateAlternative(RuleInfo);

impl RegexDuplicateAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-duplicate-alternative",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an alternative of a regular expression repeats an earlier one, so it can never be the one that matches",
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
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            walk(root, &mut |node, _| {
                if let Node::Alt(alternatives) = node
                    && alternatives.iter().enumerate().any(|(i, a)| alternatives[..i].contains(a))
                {
                    found.push((
                        site.node,
                        "an alternative of this regular expression repeats an earlier one".to_owned(),
                    ));
                }
            });
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
