use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `text.substring(i).indexOf(c)` copies the tail of the string to search it, and the
/// index it returns is relative to the copy. `text.indexOf(c, i)` searches in place and
/// returns an index into `text`; `text.startsWith(p, i)` tests without copying.
///
/// Reported is `indexOf`, `lastIndexOf` or `startsWith` with one argument on the result of
/// `substring` with one argument.
pub(crate) struct SubstringThenSearch(RuleInfo);

impl SubstringThenSearch {
    pub(crate) fn new() -> Self {
        Self(info(
            "substring-then-search",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a substring is made only to search it or test its start, where the methods that take an offset search the original string",
        ))
    }
}

impl Default for SubstringThenSearch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubstringThenSearch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["indexOf", "lastIndexOf", "startsWith"]) {
            if call.arg_count() != 1 {
                continue;
            }
            let inner = call.receiver.map(unparen).and_then(Call::of);
            if inner.is_some_and(|c| c.named("substring") && c.arg_count() == 1 && c.receiver.is_some()) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the method with an offset would search without copying the substring").emit();
        }
    }
}
