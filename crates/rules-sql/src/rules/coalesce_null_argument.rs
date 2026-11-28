use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::{call_args, call_name, is_null};

/// `COALESCE(x, NULL)`, `NVL(x, NULL)`, `ISNULL(x, NULL)`, `IFNULL(x, NULL)`: falling back
/// to NULL is no fallback, so the argument does nothing, and another value was probably
/// meant.
pub(crate) struct CoalesceNullArgument(RuleInfo);

impl CoalesceNullArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "coalesce-null-argument",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a fallback function such as `COALESCE` is given NULL as a fallback",
        ))
    }
}

impl Default for CoalesceNullArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CoalesceNullArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = call_name(call) else { continue };
            if !matches!(name.as_str(), "coalesce" | "nvl" | "isnull" | "ifnull") {
                continue;
            }
            let args = call_args(call);
            if let Some(null) = args.iter().skip(1).find(|a| is_null(**a)) {
                super::report(cx, *null, format!("NULL as a fallback of `{name}` changes nothing")).emit();
            }
        }
    }
}
