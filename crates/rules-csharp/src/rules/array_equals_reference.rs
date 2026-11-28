use crate::syntax::calls_named;
use crate::types::{is_array, type_of};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Arrays inherit `Equals` from `object`: `a.Equals(b)` is true only when both are the same
/// array, never for two arrays with the same elements. `SequenceEqual`, or
/// `StructuralComparisons.StructuralEqualityComparer`, compares the elements. The rule
/// reports `Equals` called on a variable whose declared type is an array, with an argument
/// that is also declared as an array.
pub(crate) struct ArrayEqualsReference(RuleInfo);

impl ArrayEqualsReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-equals-reference",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Equals` is called on an array, which compares references and not elements",
        ))
    }
}

impl Default for ArrayEqualsReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayEqualsReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Equals"]) {
            let Some(receiver) = call.receiver else { continue };
            if call.arg_count() != 1 || !type_of(receiver).is_some_and(|t| is_array(&t)) {
                continue;
            }
            if !call.arguments().next().and_then(type_of).is_some_and(|t| is_array(&t)) {
                continue;
            }
            cx.report(call.node, "`Equals` on arrays compares references, not elements")
                .note("use `SequenceEqual` to compare the elements")
                .emit();
        }
    }
}
