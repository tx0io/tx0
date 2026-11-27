use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, sites, walk};
use crate::scope::Scopes;

/// `(a|b|c)` chooses between single characters, which the class `[abc]` does more simply
/// and faster: the matcher tests one set instead of trying each alternative in turn.
///
/// Reported is a choice whose alternatives are all single characters.
pub(crate) struct RegexCharAlternation(RuleInfo);

impl RegexCharAlternation {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-char-alternation",
            Tier::Strict,
            Level::Warning,
            &["style", "performance"],
            "a choice between single characters in a regular expression is written with | instead of a class",
        ))
    }
}

impl Default for RegexCharAlternation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexCharAlternation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut choice = false;
            walk(root, &mut |node, _| {
                if let Node::Alt(alternatives) = node {
                    choice |= alternatives.iter().all(|a| matches!(a, Node::Char(_)));
                }
            });
            if choice {
                found.push((
                    site.node,
                    "a choice between single characters; a class such as `[abc]` does the same".to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
