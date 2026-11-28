use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::{calls, info};
use crate::scope::Scopes;

/// `parseInt` and `parseFloat` are also available as `Number.parseInt` and
/// `Number.parseFloat`, which group them with the other number functions instead of the
/// global scope. They are the same functions.
///
/// Reported are calls of the global `parseInt` and `parseFloat`. The fix, which is safe
/// since the functions are identical, writes the `Number.` form. `isNaN` and `isFinite`
/// differ from their `Number.` counterparts, which do not convert their argument, and are
/// left alone.
pub(crate) struct GlobalNumberFunction(RuleInfo);

impl GlobalNumberFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-number-function",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`parseInt` or `parseFloat` is called through the global scope instead of `Number`",
        ))
    }
}

impl Default for GlobalNumberFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalNumberFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["parseInt", "parseFloat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["parseInt", "parseFloat"]) {
            let Some(callee) = calls::callee(call) else { continue };
            let Some(name) = scopes.global(callee) else { continue };
            cx.report(callee, format!("`{name}` is also `Number.{name}`; call it there"))
                .fix(
                    Applicability::Safe,
                    format!("call `Number.{name}`"),
                    vec![replace(callee, format!("Number.{name}"))],
                )
                .emit();
        }
    }
}
