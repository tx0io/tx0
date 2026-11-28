use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::imports_from;

use super::info;

/// `.values` on a frame or series returns a `NumPy` array or an extension array depending on the
/// dtypes, and pandas documents `to_numpy()` and `.array` as its clearer replacements.
/// Checked are attribute reads named `values` that are not called, in files that import
/// pandas.
pub(crate) struct DataframeValues(RuleInfo);

impl DataframeValues {
    pub(crate) fn new() -> Self {
        Self(info(
            "dataframe-values",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`.values` is read in a pandas module, where `to_numpy()` or `.array` says what comes back",
        ))
    }
}

impl Default for DataframeValues {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataframeValues {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".values") || !imports_from(cx, "pandas") {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            if attr.child_token(IDENT).is_none_or(|t| t.text() != b"values") {
                continue;
            }
            let called =
                attr.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(attr));
            let on_self = attr.first_child().is_some_and(|r| r.text() == b"self");
            if !called && !on_self {
                cx.report(attr, "`.values` may give a NumPy or an extension array; `to_numpy()` says which")
                    .emit();
            }
        }
    }
}
