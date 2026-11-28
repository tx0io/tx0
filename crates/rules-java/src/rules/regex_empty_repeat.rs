use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, nullable, sites, walk};
use crate::scope::Scopes;

/// `(a*)*` and `(x?)+` repeat a part that can match the empty string. The repetition adds
/// nothing that its body does not already match, and makes the matcher try the empty
/// match again and again; it usually means a `*` or `?` slipped into the body.
///
/// Reported is an unbounded repetition whose body can match the empty string but contains
/// something that matches characters.
pub(crate) struct RegexEmptyRepeat(RuleInfo);

impl RegexEmptyRepeat {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-repeat",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an unbounded repetition in a regular expression repeats a part that can match nothing",
        ))
    }
}

impl Default for RegexEmptyRepeat {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyRepeat {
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
                let Node::Repeat(body, _, None, _) = node else { return };
                let mut matches_text = false;
                walk(body, &mut |inner, _| {
                    matches_text |=
                        matches!(inner, Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_));
                });
                bad |= nullable(body) && matches_text;
            });
            if bad {
                found.push((site.node, "a repetition repeats a part that can match nothing".to_owned()));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
