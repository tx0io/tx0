use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, is_true, keyword, method_call};

use super::info;

/// `inplace=True` rarely saves memory in pandas, returns `None` so that the call cannot be
/// chained, and is on its way out of the API. Assigning the returned frame keeps the code in
/// one style. Checked are method calls in files that import pandas.
pub(crate) struct PandasInplace(RuleInfo);

impl PandasInplace {
    pub(crate) fn new() -> Self {
        Self(info(
            "pandas-inplace",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a pandas method is called with `inplace=True`, which returns `None` instead of the result",
        ))
    }
}

impl Default for PandasInplace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PandasInplace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("inplace") || !imports_from(cx, "pandas") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if method_call(call).is_none() {
                continue;
            }
            let Some(value) = keyword(call, b"inplace") else { continue };
            if is_true(value) {
                let arg = value.parent().unwrap_or(value);
                cx.report(arg, "`inplace=True` makes this call return `None`; assign the result instead")
                    .emit();
            }
        }
    }
}
