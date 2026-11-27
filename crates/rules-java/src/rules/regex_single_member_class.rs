use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Item, Node, sites, walk};
use crate::scope::Scopes;

/// `[a]` matches the same as `a`, so the brackets only make the pattern longer to read.
/// Classes of a single metacharacter or space, as `[.]`, `[$]` or `[ ]`, are a common way
/// to escape it or make it visible and are left alone.
///
/// Reported is a class that is not negated and holds a single letter or digit.
pub(crate) struct RegexSingleMemberClass(RuleInfo);

impl RegexSingleMemberClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-single-member-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a bracket expression in a pattern contains just one letter or digit",
        ))
    }
}

impl Default for RegexSingleMemberClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexSingleMemberClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut single = None;
            walk(root, &mut |node, _| {
                if let Node::Class(false, list, false) = node
                    && let [Item::Char(c)] = list.as_slice()
                    && c.is_alphanumeric()
                {
                    single = Some(*c);
                }
            });
            if let Some(c) = single {
                found.push((site.node, format!("`[{c}]` matches the same as `{c}`")));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
