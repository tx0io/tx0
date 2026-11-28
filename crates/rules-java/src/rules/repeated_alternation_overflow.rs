use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, sites, walk};
use crate::scope::Scopes;

/// Java's regex engine recurses for each repetition of a group with alternatives, so
/// `(a|b)*` over a few thousand characters throws `StackOverflowError`. A character class,
/// `[ab]*`, matches the same without recursion.
///
/// Reported is an unbounded repetition of a group whose alternatives each match one
/// character.
pub(crate) struct RepeatedAlternationOverflow(RuleInfo);

impl RepeatedAlternationOverflow {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-alternation-overflow",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a regular expression repeats a group of single-character alternatives without bound, which recurses once per character and overflows the stack on long input",
        ))
    }
}

impl Default for RepeatedAlternationOverflow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedAlternationOverflow {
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
                if let Node::Repeat(body, _, None, _) = node
                    && let Node::Group(_, inner) = &**body
                    && let Node::Alt(items) = &**inner
                    && items
                        .iter()
                        .all(|i| matches!(i, Node::Char(_) | Node::Any | Node::Set(_) | Node::Class(..)))
                {
                    hit = true;
                }
            });
            if hit {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "this repetition recurses per character and can overflow the stack").emit();
        }
    }
}
