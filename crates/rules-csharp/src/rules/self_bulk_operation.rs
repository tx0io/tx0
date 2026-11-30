use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, in_test_code, may_vary, same_tokens, unparen};

/// Passing a collection to a set operation of its own is a mistake for another collection:
/// `a.UnionWith(a)` and `a.IntersectWith(a)` change nothing, `a.ExceptWith(a)` empties the
/// set, `a.IsSubsetOf(a)` and `a.SequenceEqual(a)` are always true, `a.Except(a)` is always
/// empty, and `a.AddRange(a)` doubles the list. The receiver and the argument must be the same
/// expression without calls or other effects. Tests, which call these methods on their own
/// receiver on purpose to check the edge case, are left alone.
pub(crate) struct SelfBulkOperation(RuleInfo);

impl SelfBulkOperation {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-bulk-operation",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a collection is passed to a set or bulk operation of its own, which is a no-op or has a fixed result",
        ))
    }
}

impl Default for SelfBulkOperation {
    fn default() -> Self {
        Self::new()
    }
}

/// The methods, each with what it does when given its own receiver.
const METHODS: &[(&str, &str)] = &[
    ("UnionWith", "changes nothing"),
    ("IntersectWith", "changes nothing"),
    ("ExceptWith", "removes every element"),
    ("SymmetricExceptWith", "removes every element"),
    ("IsSubsetOf", "is always true"),
    ("IsSupersetOf", "is always true"),
    ("IsProperSubsetOf", "is always false"),
    ("IsProperSupersetOf", "is always false"),
    ("SetEquals", "is always true"),
    ("Overlaps", "is true unless the set is empty"),
    ("SequenceEqual", "is always true"),
    ("Except", "is always empty"),
    ("Intersect", "keeps every distinct element"),
    ("Union", "keeps every distinct element"),
    ("AddRange", "doubles the collection"),
];

impl Rule for SelfBulkOperation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&str> = METHODS.iter().map(|(n, _)| *n).collect();
        for call in calls_named(cx, &names) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let mut args = call.arguments();
            let (Some(arg), None) = (args.next(), args.next()) else { continue };
            if !same_tokens(receiver, unparen(arg)) || may_vary(receiver) || in_test_code(cx, call.node) {
                continue;
            }
            let method = String::from_utf8_lossy(call.name.text()).into_owned();
            let effect = METHODS.iter().find(|(n, _)| *n == method).map_or("", |(_, e)| e);
            let shown = cx.one_line(receiver);
            cx.report(call.node, format!("`{shown}` is passed to its own `{method}`, which {effect}"))
                .note("another collection was probably meant")
                .emit();
        }
    }
}
