use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Node, sites, walk};
use super::support::{calls_named, enclosing_code, string_value};
use crate::scope::Scopes;

/// `matcher.group("year")` throws `IllegalArgumentException` when the pattern has no group
/// of that name, typically after a group was renamed in the pattern only.
///
/// Reported is `group`, `start` or `end` with a string literal, in a method that compiles
/// at least one pattern with named groups and none with that name.
pub(crate) struct UnknownGroupName(RuleInfo);

impl UnknownGroupName {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-group-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a matcher asks for a named group that none of the regular expressions of its method defines, which throws at run time",
        ))
    }
}

impl Default for UnknownGroupName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownGroupName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let patterns: Vec<_> = sites(cx, &scopes)
            .into_iter()
            .filter_map(|site| {
                let root = site.parsed.ok()?;
                let mut names = Vec::new();
                walk(&root, &mut |node, _| {
                    if let Node::Group(Group::Capturing(_, Some(name)), _) = node {
                        names.push(name.clone());
                    }
                });
                Some((enclosing_code(site.node).map(tx0_syntax::SyntaxNode::id), names))
            })
            .collect();
        if patterns.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["group", "start", "end"]) {
            let Some(name) = call.arguments().next().and_then(string_value) else { continue };
            if call.arg_count() != 1 {
                continue;
            }
            let owner = enclosing_code(node).map(tx0_syntax::SyntaxNode::id);
            let here: Vec<&Vec<String>> =
                patterns.iter().filter(|(o, _)| *o == owner).map(|(_, n)| n).collect();
            if here.is_empty() || here.iter().all(|n| n.is_empty()) {
                continue;
            }
            if !here.iter().any(|n| n.contains(&name)) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "no pattern of this method has a group of this name").emit();
        }
    }
}
