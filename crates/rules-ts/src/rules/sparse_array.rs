use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::ARRAY_EXPR;

use super::info;
use crate::scope::access;
use crate::syntax::{holes, recovered};

/// `[red, , blue]`: a doubled comma between two elements leaves a hole in an array, which
/// reads as `undefined` but is skipped by `forEach`, `map` and the other methods, and is
/// usually a slip.
///
/// Only single holes between elements are reported. Holes at the start, as in
/// `[, null, undefined]`, and runs of holes are written on purpose, often to test how code
/// treats them, and a trailing comma is not a hole. Arrays that are the target of a
/// destructuring assignment, as in `[first, , third] = list`, use holes to skip elements
/// and are left alone.
pub(crate) struct SparseArray(RuleInfo);

impl SparseArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "sparse-array",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an array literal has a hole between two elements",
        ))
    }
}

impl Default for SparseArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SparseArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ARRAY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for array in cx.nodes_of(ARRAY_EXPR) {
            let holes = holes(array);
            if holes.is_empty() || access(array).writes() || recovered(array) {
                continue;
            }
            let length = array.children().count() + holes.len();
            let between = holes
                .iter()
                .any(|&i| i > 0 && i + 1 < length && !holes.contains(&(i - 1)) && !holes.contains(&(i + 1)));
            if between {
                cx.report(array, "this array has a hole between two elements, which most array methods skip")
                    .emit();
            }
        }
    }
}
