use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR, LITERAL, STRING};

use super::info;
use crate::syntax::{arguments, member, recovered, token_str, unparen};

/// `scores.sort()`: without a compare function, `sort` and `toSorted` convert the elements
/// to strings and order them by UTF-16 code units, so `[10, 9, 1]` becomes `[1, 10, 9]`
/// and names sort upper case before lower case. A compare function, as `(a, b) => a - b`
/// or `a.localeCompare(b)`, says which order is meant.
///
/// Arrays of strings that are meant to be in code unit order are sorted this way on
/// purpose, which is why the rule is strict. Arrays known to hold strings are left alone:
/// the keys of an object, the pieces of `split`, a list of string literals; and so is
/// `URLSearchParams.sort()`, which takes no compare function.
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
            let Some((receiver, method @ ("sort" | "toSorted"))) = call.first_child().and_then(member) else {
                continue;
            };
            if of_strings(receiver) {
                continue;
            }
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

/// Whether a value is known to be an array of strings, or search parameters: see
/// [`SortWithoutComparator`].
fn of_strings(receiver: tx0_syntax::SyntaxNode<'_>) -> bool {
    let receiver = unparen(receiver);
    let kind = receiver.kind();
    if kind == CALL_EXPR {
        let Some((object, name)) = receiver.first_child().and_then(member) else { return false };
        return match name {
            "split" | "getOwnPropertyNames" => true,
            "keys" => object.last_token().is_some_and(|t| token_str(t) == "Object"),
            _ => false,
        };
    }
    if kind == ARRAY_EXPR {
        let mut elements = receiver.children().peekable();
        return elements.peek().is_some()
            && elements.all(|e| e.kind() == LITERAL && e.first_token().is_some_and(|t| t.kind() == STRING));
    }
    receiver.last_token().is_some_and(|t| {
        let name = token_str(t);
        name.ends_with("searchParams") || name.ends_with("SearchParams")
    })
}
