use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, Node, parse, patterns, walk};

/// A repeated group that can match nothing, as `(a*)*` or `(?:)+`, can repeat any number of
/// times at the same position. Engines guard against an endless loop, but the pattern
/// matches more ways than intended, and backtracking through them can take very long.
///
/// Reported are unbounded repetitions of a group whose alternatives can all match the
/// empty string.
pub(crate) struct EmptyRepetition(RuleInfo);

impl EmptyRepetition {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-repetition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern repeats a group that can match the empty string, which loops without consuming input",
        ))
    }
}

impl Default for EmptyRepetition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyRepetition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        fn empty(node: &Node) -> bool {
            match &node.kind {
                Kind::Quantified { min, atom, .. } => *min == 0 || empty(atom),
                Kind::Group { lookaround: true, .. } | Kind::Anchor(_) => true,
                Kind::Group { body, .. } => body.iter().any(|a| a.iter().all(empty)),
                Kind::Escape(e) => e == "b" || e == "B",
                _ => false,
            }
        }
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let looping = nodes.iter().any(|n| match &n.kind {
                Kind::Quantified { atom, max: None, .. } => {
                    matches!(atom.kind, Kind::Group { lookaround: false, .. }) && empty(atom)
                }
                _ => false,
            });
            if looping {
                cx.report(cx.tree().node(found.node), "this pattern repeats a group that can match nothing")
                    .emit();
            }
        }
    }
}
