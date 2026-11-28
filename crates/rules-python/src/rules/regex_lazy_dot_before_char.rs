use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// `".*?"` tries to end the match after every character until it sees `"`; `"[^"]*"` reads up to
/// the quote in one pass and states what may appear in between. The two differ only when the
/// text spans lines, where `.` stops at a newline and the class does not.
pub(crate) struct RegexLazyDotBeforeChar(RuleInfo);

impl RegexLazyDotBeforeChar {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-lazy-dot-before-char",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a pattern uses a lazy `.*?` or `.+?` followed by one character, where a negated class finds the same text without backtracking",
        ))
    }
}

impl Default for RegexLazyDotBeforeChar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexLazyDotBeforeChar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let found = tree.walk().into_iter().any(|node| {
                let Node::Concat(items) = node else { return false };
                items.windows(2).any(|w| ends_with_lazy_dot(&w[0]) && matches!(&w[1], Node::Char(_)))
            });
            if found {
                cx.report(pattern.literal, "a negated class up to the next character avoids the lazy `.*?`")
                    .emit();
            }
        }
    }
}

/// Whether a node ends with a lazy `.*?` or `.+?`, directly or at the end of a group.
fn ends_with_lazy_dot(node: &Node) -> bool {
    match node {
        Node::Repeat(inner, q) => {
            q.lazy && q.unbounded() && matches!(inner.as_ref(), Node::Set(s) if s == ".")
        }
        Node::Group(
            crate::regex_tree::Group::Capturing
            | crate::regex_tree::Group::Named(_)
            | crate::regex_tree::Group::NonCapturing,
            inner,
        ) => ends_with_lazy_dot(inner),
        Node::Concat(items) => items.last().is_some_and(ends_with_lazy_dot),
        _ => false,
    }
}
