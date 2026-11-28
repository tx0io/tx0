use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR, LITERAL, TEMPLATE_EXPR};

use super::info;
use crate::syntax::{discarded, member, recovered, unparen};

/// `name.trim();`, `list.toSorted();`, `price.toFixed(2);`: these methods leave the value
/// they are called on alone and return a new one. Called as a statement, the new value is
/// lost and nothing changes. `name = name.trim()` was meant.
///
/// The methods are those of strings, numbers and arrays whose names no common library
/// reuses for methods with effects: `trimStart`, `trimEnd`, `toUpperCase`, `toLowerCase`,
/// `toLocaleUpperCase`, `toLocaleLowerCase`, `padStart`, `padEnd`, `toFixed`,
/// `toPrecision`, `toExponential`, `toSorted`, `toReversed` and `toSpliced`. On a string,
/// template or array literal, `trim`, `concat`, `slice`, `replace`, `replaceAll` and `split`
/// count as well. `trim` and `normalize` on other values are left alone: caches and DOM
/// nodes have methods of those names that change them.
pub(crate) struct DiscardedNewValue(RuleInfo);

impl DiscardedNewValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-new-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method that returns a new string, number or array is called as a statement and its result is lost",
        ))
    }
}

impl Default for DiscardedNewValue {
    fn default() -> Self {
        Self::new()
    }
}

const PURE: [&str; 14] = [
    "padEnd",
    "padStart",
    "toExponential",
    "toFixed",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toPrecision",
    "toReversed",
    "toSorted",
    "toSpliced",
    "toUpperCase",
    "trimEnd",
    "trimStart",
];

const PURE_ON_LITERALS: [&str; 6] = ["concat", "replace", "replaceAll", "slice", "split", "trim"];

impl Rule for DiscardedNewValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = call.first_child().and_then(member) else { continue };
            let object = unparen(object);
            let literal = [LITERAL, TEMPLATE_EXPR, ARRAY_EXPR].contains(&object.kind());
            if !(PURE.contains(&method) || (literal && PURE_ON_LITERALS.contains(&method))) {
                continue;
            }
            if !discarded(call) || recovered(call) {
                continue;
            }
            cx.report(call, format!("`{method}` returns a new value, which is thrown away here"))
                .note("assign the result, or remove the call")
                .emit();
        }
    }
}
