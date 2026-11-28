use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{ARROW_FUNCTION, EXPR_STMT, NEW_EXPR};

use super::{calls, info};
use crate::scope::Scopes;

/// `new Object()` builds an empty object, which `{}` writes shorter and without looking
/// up a global that a script could have replaced.
///
/// Reported are `new Object()` and `Object()` calls of the global `Object` without
/// arguments. The fix, which is safe, writes `{}`, in parentheses where a statement or an
/// arrow body would otherwise start with a brace.
pub(crate) struct ObjectConstructorCall(RuleInfo);

impl ObjectConstructorCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-constructor-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an empty object is built by calling `Object` instead of writing `{}`",
        ))
    }
}

impl Default for ObjectConstructorCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectConstructorCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["Object"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["Object"]) {
            let Some(callee) = calls::callee(call) else { continue };
            if scopes.global(callee) != Some("Object") || !calls::args(call).is_empty() {
                continue;
            }
            // A brace that starts a statement or an arrow body would open a block.
            let first = call.first_token();
            let starts_statement =
                call.ancestors().find(|a| a.kind() == EXPR_STMT).is_some_and(|s| s.first_token() == first)
                    || call.parent().is_some_and(|p| p.kind() == ARROW_FUNCTION);
            let replacement = if starts_statement { "({})" } else { "{}" };
            let written = if call.kind() == NEW_EXPR { "new Object()" } else { "Object()" };
            cx.report(call, format!("`{written}` builds an empty object; write `{{}}`"))
                .fix(Applicability::Safe, "write `{}`", vec![replace(call, replacement)])
                .emit();
        }
    }
}
