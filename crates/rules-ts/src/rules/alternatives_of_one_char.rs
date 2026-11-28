use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, Node, parse, patterns, walk};

/// `[abc]` matches one of the characters in a single step, where `a|b|c` tries each
/// alternative in turn and needs a group. The class is shorter and faster.
///
/// Reported are groups and patterns with two or more alternatives that are each a single
/// literal character.
pub(crate) struct AlternativesOfOneChar(RuleInfo);

impl AlternativesOfOneChar {
    pub(crate) fn new() -> Self {
        Self(info(
            "alternatives-of-one-char",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an alternation lists single characters, as `(a|b|c)`, where a character class says the same",
        ))
    }
}

impl Default for AlternativesOfOneChar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AlternativesOfOneChar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let single = |alternatives: &[Vec<Node>]| {
                alternatives.len() >= 2
                    && alternatives.iter().all(|a| match a.as_slice() {
                        [Node { kind: Kind::Char(_), .. }] => true,
                        [Node { kind: Kind::Escape(e), .. }] => {
                            e.chars().count() == 1 && !e.starts_with(|c: char| c.is_ascii_alphanumeric())
                        }
                        _ => false,
                    })
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let grouped = nodes
                .iter()
                .any(|n| matches!(&n.kind, Kind::Group { lookaround: false, body, .. } if single(body)));
            if single(&parsed) || grouped {
                cx.report(
                    cx.tree().node(found.node),
                    "this alternation of single characters is a character class",
                )
                .emit();
            }
        }
    }
}
