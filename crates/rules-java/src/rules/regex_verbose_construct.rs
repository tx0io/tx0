use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Item, Node, sites, walk};
use crate::scope::Scopes;

/// `[0-9]`, `{0,1}`, `{1,}` and `{0,}` say what `\d`, `?`, `+` and `*` say, in more
/// characters to read.
///
/// Reported is a regular expression with one of these.
pub(crate) struct RegexVerboseConstruct(RuleInfo);

impl RegexVerboseConstruct {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-long-form-shorthand",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a regular expression spells out a class or quantifier that has a short form, such as `[0-9]` for `\\d` or `{0,1}` for `?`",
        ))
    }
}

impl Default for RegexVerboseConstruct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexVerboseConstruct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut verbose = None;
            walk(root, &mut |node, _| {
                if let Node::Class(false, items, false) = node
                    && items.as_slice() == [Item::Range('0', '9')]
                {
                    verbose = Some("`[0-9]` is `\\d`");
                }
            });
            let source = &site.source;
            if verbose.is_none() {
                verbose = if source.contains("{0,1}") {
                    Some("`{0,1}` is `?`")
                } else if source.contains("{1,}") {
                    Some("`{1,}` is `+`")
                } else if source.contains("{0,}") {
                    Some("`{0,}` is `*`")
                } else {
                    None
                };
            }
            if let Some(message) = verbose {
                found.push((site.node, message));
            }
        }
        for (node, message) in found {
            cx.report(node, format!("{message} written the long way")).emit();
        }
    }
}
