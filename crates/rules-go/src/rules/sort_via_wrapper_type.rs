use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `sort.Sort(sort.StringSlice(names))` wraps the slice in a type of `sort` only to call
/// `Sort` on it, which `sort.Strings(names)` does in one call; the same holds for
/// `IntSlice` and `Float64Slice`. Since Go 1.21 `slices.Sort` sorts any ordered slice.
///
/// Reported are calls of `sort.Sort` and `sort.Stable` whose argument is a conversion to
/// `sort.StringSlice`, `sort.IntSlice` or `sort.Float64Slice`.
pub(crate) struct SortViaWrapperType(RuleInfo);

impl SortViaWrapperType {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-via-wrapper-type",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a slice is wrapped in a type of `sort` to be sorted, which a function of `sort` does directly",
        ))
    }
}

impl Default for SortViaWrapperType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortViaWrapperType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"sort") || !cx.text().contains("Slice(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"sort", b"Sort" | b"Stable"))) {
                continue;
            }
            let [wrapped] = arguments(call)[..] else { continue };
            let instead = match called(&scopes, unparen(wrapped)) {
                Some((b"sort", b"StringSlice")) => "sort.Strings",
                Some((b"sort", b"IntSlice")) => "sort.Ints",
                Some((b"sort", b"Float64Slice")) => "sort.Float64s",
                _ => continue,
            };
            cx.report(call, format!("`{instead}` sorts the slice without the wrapper"))
                .note("or use `slices.Sort`")
                .emit();
        }
    }
}
