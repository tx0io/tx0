use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, member, recovered};

/// `scores.sort()`: without a compare function, `sort` and `toSorted` convert the elements
/// to strings and order them by UTF-16 code units, so `[10, 9, 1]` becomes `[1, 10, 9]`
/// and names sort upper case before lower case. A compare function, as `(a, b) => a - b`
/// or `a.localeCompare(b)`, says which order is meant.
///
/// Arrays of strings that are meant to be in code unit order are sorted this way on
/// purpose, which is why the rule is strict.
pub(crate) struct SortWithoutComparator(RuleInfo);

impl SortWithoutComparator {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-without-comparator",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`sort` or `toSorted` is called without a compare function and orders elements as strings",
        ))
    }
}

impl Default for SortWithoutComparator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortWithoutComparator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["sort", "toSorted"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `sort` and `toSorted` are looked at.
        let text = cx.text();
        if !text.contains("sort") && !text.contains("toSorted") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method @ ("sort" | "toSorted"))) = call.first_child().and_then(member) else {
                continue;
            };
            if !arguments(call).is_empty() || call.child(tx0_ts::kind::ARG_LIST).is_none() || recovered(call)
            {
                continue;
            }
            cx.report(
                call,
                format!("`{method}()` without a compare function orders the elements as strings"),
            )
            .emit();
        }
    }
}
