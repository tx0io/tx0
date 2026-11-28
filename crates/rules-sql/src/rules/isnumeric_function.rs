use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::call_name;

/// `ISNUMERIC` returns 1 for strings that no numeric type accepts, such as `'$'`, `'.'`,
/// `'1e5'` or `'-'`, so a conversion it approved can still fail. `TRY_CONVERT` or
/// `TRY_CAST` to the type needed answers the real question.
pub(crate) struct IsnumericFunction(RuleInfo);

impl IsnumericFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "isnumeric-function",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`ISNUMERIC` is used, which accepts strings that do not convert to a number",
        ))
    }
}

impl Default for IsnumericFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IsnumericFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).as_deref() == Some("isnumeric") {
                super::report(
                    cx,
                    call,
                    "`ISNUMERIC` accepts values such as '$' that no number type takes; use `TRY_CONVERT`",
                )
                .emit();
            }
        }
    }
}
