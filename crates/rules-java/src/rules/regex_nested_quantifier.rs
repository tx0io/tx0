use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Mode, Node, items, nullable, sites, walk};
use crate::scope::Scopes;

/// `(\w+\s?)*$` takes time exponential in the length of an input that almost matches: the
/// inner `\w+` and the outer `*` can split the same characters in very many ways, and the
/// matcher of `java.util.regex` tries them all before it gives up. On input from outside
/// this is a denial of service (CWE-1333).
///
/// Reported is an unbounded greedy or reluctant repetition whose body is another unbounded
/// repetition with nothing else in it that must match, as in `(a+)+` or `(\w+\s?)*`, but not
/// `(\S+\s+)*`, whose two required parts split the input one way only.
/// Possessive quantifiers and atomic groups, which never retry, are left alone.
pub(crate) struct RegexNestedQuantifier(RuleInfo);

impl RegexNestedQuantifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-nested-quantifier",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-1333"],
            "a repeated part of a regular expression contains another unbounded repetition, which can take exponential time",
        ))
    }
}

impl Default for RegexNestedQuantifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNestedQuantifier {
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
                let Node::Repeat(body, _, None, mode) = node else { return };
                if *mode == Mode::Possessive {
                    return;
                }
                let mut body: &Node = body;
                while let Node::Group(Group::Capturing(..) | Group::NonCapturing, inner) = body {
                    body = inner;
                }
                let list = items(body);
                let unbounded =
                    |n: &Node| matches!(n, Node::Repeat(_, _, None, Mode::Greedy | Mode::Reluctant));
                if list.iter().any(unbounded)
                    && list.iter().all(|n| unbounded(n) || nullable(n))
                    && list.iter().filter(|n| !nullable(n)).count() <= 1
                {
                    bad = true;
                }
            });
            if bad {
                found.push((
                    site.node,
                    "a repetition inside a repetition lets this regular expression take exponential time"
                        .to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
