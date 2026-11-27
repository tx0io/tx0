use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Node, items, sites, walk};
use crate::scope::Scopes;

/// `(?=a)b` asks for an `a` at the current position and then matches a `b` at the same
/// position, which cannot both hold; `(?!a)a` asks for the opposite of what follows. The
/// lookahead or the character after it is wrong.
///
/// Reported is a positive lookahead whose first character differs from the character that
/// follows the lookahead, and a negative lookahead of exactly the character that follows
/// it, unless the pattern ignores case.
pub(crate) struct RegexContradictoryLookahead(RuleInfo);

impl RegexContradictoryLookahead {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-impossible-lookahead",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a lookahead in a regular expression contradicts the character that follows it, so the pattern never matches",
        ))
    }
}

impl Default for RegexContradictoryLookahead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexContradictoryLookahead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            if !site.flags_known() || site.has_flag("CASE_INSENSITIVE", 'i') {
                continue;
            }
            let mut bad = false;
            walk(root, &mut |node, _| {
                for pair in items(node).windows(2) {
                    let (Node::Group(Group::Lookahead(negative), body), Node::Char(next)) =
                        (&pair[0], &pair[1])
                    else {
                        continue;
                    };
                    let first = items(body).first();
                    bad |= if *negative {
                        **body == Node::Char(*next)
                    } else {
                        matches!(first, Some(Node::Char(c)) if c != next)
                    };
                }
            });
            if bad {
                found.push((
                    site.node,
                    "a lookahead contradicts the character after it, so this never matches".to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
