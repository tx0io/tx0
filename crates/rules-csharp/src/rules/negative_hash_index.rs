use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BRACKETED_ARG_LIST, ELEMENT_ACCESS};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, operation, unparen};

use super::info;

/// `GetHashCode()` returns negative values as often as positive ones, and the remainder of a
/// negative value is negative, so `buckets[key.GetHashCode() % buckets.Length]` throws
/// `IndexOutOfRangeException` for about half of all keys. Clearing the sign bit first, or
/// an unsigned remainder, keeps the index in range.
pub(crate) struct NegativeHashIndex(RuleInfo);

impl NegativeHashIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-hash-index",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a hash code taken modulo a size is used as an index, which is negative for negative hash codes",
        ))
    }
}

impl Default for NegativeHashIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeHashIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["GetHashCode"]) {
            return;
        }
        for access in cx.nodes_of(ELEMENT_ACCESS) {
            let Some(args) = access.child(BRACKETED_ARG_LIST) else { continue };
            let mut values = args.children().filter_map(tx0_syntax::SyntaxNode::first_child);
            let (Some(index), None) = (values.next(), values.next()) else { continue };
            let Some(op) = operation(unparen(index)) else { continue };
            if op.operator != "%" {
                continue;
            }
            if Call::of(unparen(op.left)).is_some_and(|c| c.named("GetHashCode") && c.arg_count() == 0) {
                cx.report(index, "a hash code can be negative, and so can this index")
                    .note("clear the sign bit with `& int.MaxValue` first")
                    .emit();
            }
        }
    }
}
