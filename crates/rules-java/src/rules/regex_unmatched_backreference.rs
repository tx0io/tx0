use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, sites, walk};
use crate::scope::Scopes;

/// `(a)\2` refers to a second group that does not exist, and `\1(a)` to a group that has
/// not matched yet when the reference is reached: such a reference never matches, so the
/// whole alternative never does. `Pattern` reads a back reference by number without
/// checking that the group exists before it.
///
/// Reported is a numbered back reference to a group that is not opened before it in the
/// pattern.
pub(crate) struct RegexUnmatchedBackreference(RuleInfo);

impl RegexUnmatchedBackreference {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unmatched-backreference",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a pattern refers back to a capture that does not exist yet at that point",
        ))
    }
}

impl Default for RegexUnmatchedBackreference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnmatchedBackreference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            walk(root, &mut |node, _| {
                if let Node::Backref(number, before) = node
                    && number > before
                {
                    found.push((site.node, format!("`\\{number}` refers to a group that is not defined before it, so it never matches")));
                }
            });
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
