use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Mode, Node, sites, walk};
use crate::scope::Scopes;

/// `"(.*?)"` tries to stop after each character and backtracks to look for the quote;
/// `"([^"]*)"` takes every non-quote character in one pass and says what is matched.
///
/// Reported is `.*?` or `.+?` directly followed by a single character.
pub(crate) struct ReluctantAnyBeforeDelimiter(RuleInfo);

impl ReluctantAnyBeforeDelimiter {
    pub(crate) fn new() -> Self {
        Self(info(
            "reluctant-any-before-delimiter",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a regular expression matches up to a delimiter with a reluctant `.*?`, where a negated class of the delimiter matches without backtracking",
        ))
    }
}

impl Default for ReluctantAnyBeforeDelimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReluctantAnyBeforeDelimiter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut hit = false;
            walk(root, &mut |node, _| {
                if let Node::Seq(items) = node {
                    for pair in items.windows(2) {
                        let first = match &pair[0] {
                            Node::Group(_, inner) => &**inner,
                            other => other,
                        };
                        if let (Node::Repeat(body, _, None, Mode::Reluctant), Node::Char(_)) =
                            (first, &pair[1])
                            && **body == Node::Any
                        {
                            hit = true;
                        }
                    }
                }
            });
            if hit {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "a negated class of the delimiter would match this without backtracking").emit();
        }
    }
}
