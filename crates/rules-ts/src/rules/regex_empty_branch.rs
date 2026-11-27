use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, Node, parse, patterns, walk};
use crate::syntax::recovered;

/// `/jpg|png|/`, `/(|-)\d+/`, `/a()b/`: an empty alternative matches the empty string, so
/// the alternation as a whole always matches, and an empty group matches nothing useful.
/// Usually a `|` too many was typed, or something was deleted from the group.
///
/// An empty alternative is reported in a pattern or group with more than one alternative;
/// `(?:)` alone, sometimes written to match nothing on purpose, is reported as an empty
/// group only when it captures.
pub(crate) struct RegexEmptyBranch(RuleInfo);

impl RegexEmptyBranch {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-branch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a regular expression has an empty alternative or an empty capturing group",
        ))
    }
}

impl Default for RegexEmptyBranch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyBranch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let mut problem = empty_alternative(&parsed)
                .then_some("this pattern has an empty alternative, which always matches");
            for node in &nodes {
                if let Kind::Group { capturing, body, .. } = &node.kind {
                    if empty_alternative(body) {
                        problem =
                            Some("a group in this pattern has an empty alternative, which always matches");
                    } else if *capturing && body.len() == 1 && body[0].is_empty() {
                        problem = Some("this pattern has an empty group `()`");
                    }
                }
            }
            let node = cx.tree().node(found.node);
            if let Some(message) = problem.filter(|_| !recovered(node)) {
                cx.report(node, message).emit();
            }
        }
    }
}

fn empty_alternative(alternatives: &[Vec<Node>]) -> bool {
    alternatives.len() > 1 && alternatives.iter().any(Vec::is_empty)
}
