use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::{call_args, call_name, same_code};

/// `NULLIF(x, x)` is always NULL, and `COALESCE(x, x)` or `NVL(x, x)` always `x`: the second
/// argument repeats the first, where another expression was meant.
pub(crate) struct NullifIdenticalArguments(RuleInfo);

impl NullifIdenticalArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-function-arguments",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`NULLIF`, `COALESCE`, `NVL` or `ISNULL` is given the same expression twice",
        ))
    }
}

impl Default for NullifIdenticalArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullifIdenticalArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = call_name(call) else { continue };
            if !matches!(name.as_str(), "nullif" | "coalesce" | "nvl" | "isnull" | "ifnull") {
                continue;
            }
            let args = call_args(call);
            for (i, arg) in args.iter().enumerate().skip(1) {
                if args[..i].iter().any(|a| same_code(*a, *arg)) {
                    let message = if name == "nullif" {
                        "`NULLIF` of an expression and itself is always NULL".to_owned()
                    } else {
                        format!("this argument of `{name}` repeats an earlier one")
                    };
                    super::report(cx, *arg, message).emit();
                    break;
                }
            }
        }
    }
}
