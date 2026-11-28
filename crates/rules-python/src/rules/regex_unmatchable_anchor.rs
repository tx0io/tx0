use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::Args;
use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// Outside multiline mode, `$` matches only at the end of the text (or before a final newline)
/// and `^` only at its start, so `abc$def` and `abc^def` can never match. The anchor was
/// probably meant to be escaped, as in `\$`. Patterns with `re.MULTILINE` or other flags, or
/// with `(?m)`, are left alone.
pub(crate) struct RegexUnmatchableAnchor(RuleInfo);

impl RegexUnmatchableAnchor {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unmatchable-anchor",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern requires a character after `$` or before `^`, which can never match without multiline mode",
        ))
    }
}

impl Default for RegexUnmatchableAnchor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnmatchableAnchor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('$') && !cx.text().contains('^') {
            return;
        }
        for pattern in patterns(cx) {
            if pattern.verbose || pattern.value.contains("(?") {
                continue;
            }
            if Args::of(pattern.call).is_some_and(|a| {
                a.positional.len() > 1 && pattern.function == "re.compile"
                    || a.keyword("flags").is_some()
                    || a.positional.len() > 2
            }) {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let never = tree.walk().into_iter().any(|node| {
                let Node::Concat(items) = node else { return false };
                items.windows(2).any(|w| {
                    matches!((&w[0], &w[1]), (Node::Anchor('$'), Node::Char(c)) if *c != '\n')
                        || matches!((&w[0], &w[1]), (Node::Char(_) | Node::Set(_), Node::Anchor('^')))
                })
            });
            if never {
                cx.report(pattern.literal, "a character next to this anchor can never be matched").emit();
            }
        }
    }
}
