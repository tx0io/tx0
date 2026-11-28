use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Mode, Node, items, matches_char, sites, walk};
use crate::scope::Scopes;

/// `.*+x` never matches: a possessive quantifier takes as much as it can and gives
/// nothing back, so `.*+` eats the `x` too and the pattern fails at the `x`. A possessive
/// quantifier is only safe when what follows cannot match what it repeats.
///
/// Reported is an unbounded possessive quantifier on a single character, class or `.`,
/// followed directly by a character that it also matches.
pub(crate) struct RegexPossessiveStarves(RuleInfo);

impl RegexPossessiveStarves {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-possessive-starves",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a possessive quantifier takes the characters that the next part of the regular expression needs, so it never matches",
        ))
    }
}

impl Default for RegexPossessiveStarves {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexPossessiveStarves {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut bad = false;
            walk(root, &mut |node, _| {
                for pair in items(node).windows(2) {
                    if let (Node::Repeat(body, _, None, Mode::Possessive), Node::Char(c)) =
                        (&pair[0], &pair[1])
                        && matches_char(body, *c) == Some(true)
                    {
                        bad = true;
                    }
                }
            });
            if bad {
                found.push((
                    site.node,
                    "a possessive quantifier takes the character that follows it, so this never matches"
                        .to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
