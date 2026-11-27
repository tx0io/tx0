use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, sites, walk};
use crate::scope::Scopes;

/// `a{1}` matches the same as `a`, and `a{0}` matches nothing, as if `a` were not there.
/// The first is noise; the second usually a mistake.
///
/// Reported is a quantifier `{1}`, `{1,1}`, `{0}` or `{0,0}`.
pub(crate) struct RegexRedundantQuantifier(RuleInfo);

impl RegexRedundantQuantifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-redundant-quantifier",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a regular expression has a quantifier {1}, which changes nothing, or {0}, which removes its part",
        ))
    }
}

impl Default for RegexRedundantQuantifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexRedundantQuantifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut what = None;
            walk(root, &mut |node, _| {
                if let Node::Repeat(_, min, Some(max), _) = node
                    && min == max
                    && *min <= 1
                {
                    what = Some(*min);
                }
            });
            if let Some(count) = what {
                let message = if count == 1 {
                    "the quantifier `{1}` changes nothing"
                } else {
                    "the quantifier `{0}` removes the part before it"
                };
                found.push((site.node, message.to_owned()));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
