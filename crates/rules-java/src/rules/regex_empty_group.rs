use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Node, sites, walk};
use crate::scope::Scopes;

/// `foo()bar` and `(?:)` contain a group with nothing in it, which matches the empty
/// string and does nothing else. It is usually left over from an edit, or what belonged in
/// it went missing.
///
/// Reported is a capturing, non-capturing, atomic or flag group with an empty body.
pub(crate) struct RegexEmptyGroup(RuleInfo);

impl RegexEmptyGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-group",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a group of a regular expression is empty, so it matches nothing",
        ))
    }
}

impl Default for RegexEmptyGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut empty = false;
            walk(root, &mut |node, _| {
                if let Node::Group(kind, body) = node
                    && **body == Node::Empty
                    && !matches!(kind, Group::Lookahead(_) | Group::Lookbehind(_))
                {
                    empty = true;
                }
            });
            if empty {
                found.push((site.node, "this regular expression has an empty group".to_owned()));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
