use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::regex::{Node, sites};
use super::support::info_with;
use super::support::limit;
use crate::scope::Scopes;

/// A long regular expression packs many decisions into one string. Splitting it, naming
/// its parts or the `COMMENTS` flag make it readable.
///
/// The score counts one for each alternative after the first, each quantifier, each group
/// and each character class, plus one for each level such a part is nested in. Reported is
/// a pattern whose score is above the parameter `max`, 20 by default.
pub(crate) struct ComplexRegex(RuleInfo);

impl ComplexRegex {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "complex-regex",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a regular expression has more parts than the limit, so it is hard to read and to change safely",
            &[("max", ParamValue::Integer(20), "the most points a regular expression may score")],
        ))
    }
}

impl Default for ComplexRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComplexRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let score = score(root, 0);
            if score > max {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, format!("this regular expression scores more than {max}")).emit();
        }
    }
}

/// The complexity score of a part of a pattern nested at `depth`.
fn score(node: &Node, depth: usize) -> usize {
    match node {
        Node::Seq(items) => items.iter().map(|i| score(i, depth)).sum(),
        Node::Alt(items) => {
            items.len().saturating_sub(1) * (1 + depth)
                + items.iter().map(|i| score(i, depth + 1)).sum::<usize>()
        }
        Node::Group(_, body) | Node::Repeat(body, ..) => 1 + depth + score(body, depth + 1),
        Node::Class(..) => 1 + depth,
        _ => 0,
    }
}
