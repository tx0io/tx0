use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;
use crate::regex_tree::{Node, parse};

use super::info;

/// In `(a+)+` or `(\w+\s?)*`, a run of matching characters can be split between the inner and
/// the outer repetition in exponentially many ways. When the rest of the pattern fails, the
/// regular expression engine tries them all, and a short input can hang the program. The
/// inner part is reported when everything else in the group can match nothing, so the split
/// is free.
pub(crate) struct RegexNestedRepetition(RuleInfo);

impl RegexNestedRepetition {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-nested-repetition",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1333", "performance"],
            "a repeated group of a pattern holds a part that is itself repeated without bound and can match the same text, which backtracks exponentially",
        ))
    }
}

impl Default for RegexNestedRepetition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNestedRepetition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let Some(tree) = parse(&pattern.value) else { continue };
            let nested = tree.walk().into_iter().any(|node| {
                let Node::Repeat(inner, outer) = node else { return false };
                if !outer.unbounded() || outer.possessive {
                    return false;
                }
                let items: Vec<&Node> = match inner.ungrouped() {
                    Node::Concat(items) => items.iter().collect(),
                    other => vec![other],
                };
                items.iter().enumerate().any(|(at, item)| {
                    matches!(item, Node::Repeat(_, q) if q.unbounded() && !q.possessive)
                        && items.iter().enumerate().all(|(other, rest)| other == at || rest.nullable())
                })
            });
            if nested {
                cx.report(
                    pattern.literal,
                    "a repetition inside a repetition can backtrack exponentially on a failing input",
                )
                .emit();
            }
        }
    }
}
