use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Node, sites, walk};
use crate::scope::Scopes;

/// `(?:abc)d` groups `abc` without capturing it, repeating it or limiting a choice, so the
/// group changes nothing and only makes the pattern longer.
///
/// Reported is a non-capturing group that is not under a quantifier and whose body is not a
/// choice of alternatives.
pub(crate) struct RegexRedundantGroup(RuleInfo);

impl RegexRedundantGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-redundant-group",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a non-capturing group of a regular expression neither holds a choice nor is repeated, so it changes nothing",
        ))
    }
}

impl Default for RegexRedundantGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexRedundantGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut redundant = false;
            walk(root, &mut |node, path| {
                if let Node::Group(Group::NonCapturing, body) = node
                    && !matches!(**body, Node::Alt(_))
                    && !matches!(path.last(), Some(Node::Repeat(..)))
                {
                    redundant = true;
                }
            });
            if redundant {
                found.push((site.node, "a non-capturing group here changes nothing".to_owned()));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
