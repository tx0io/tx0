use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, items, sites, walk};
use crate::scope::Scopes;

/// `"a   b"` asks for exactly three spaces, which a reader can hardly count, and which an
/// editor may change. `a {3}b` says the same plainly.
///
/// Reported is a run of two or more literal spaces in a pattern.
pub(crate) struct RegexRepeatedSpaces(RuleInfo);

impl RegexRepeatedSpaces {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-repeated-spaces",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a regular expression holds several spaces in a row, which are hard to count",
        ))
    }
}

impl Default for RegexRepeatedSpaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexRepeatedSpaces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut run = false;
            walk(root, &mut |node, _| {
                if matches!(node, Node::Seq(_)) {
                    run |= items(node).windows(2).any(|p| p[0] == Node::Char(' ') && p[1] == Node::Char(' '));
                }
            });
            if run {
                found.push((
                    site.node,
                    "several spaces in a row; a quantifier such as ` {3}` shows the count".to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
