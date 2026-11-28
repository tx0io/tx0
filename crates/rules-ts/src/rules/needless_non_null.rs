use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, CLASS_EXPR, FUNCTION_EXPR, LITERAL, NEW_EXPR, NON_NULL_EXPR, OBJECT_EXPR,
    TEMPLATE_EXPR, THIS_EXPR,
};

use super::info;
use crate::syntax::{Constant, constant, recovered, unparen};

/// `"label"!`, `new Map()!`, `value!!`: a non-null assertion on a value that can never be
/// `null` or `undefined`, such as a literal other than `null`, a new object, a function,
/// `this`, or a value already asserted, does nothing. It suggests a doubt that does not
/// exist, or a leftover from code that changed.
///
/// The fix drops the `!` and is safe.
pub(crate) struct NeedlessNonNull(RuleInfo);

impl NeedlessNonNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-non-null",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `!` is applied to a value that can never be `null` or `undefined`",
        ))
    }
}

impl Default for NeedlessNonNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessNonNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NON_NULL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assertion in cx.nodes_of(NON_NULL_EXPR) {
            let Some(operand) = assertion.first_child() else { continue };
            let inner = unparen(operand);
            let kind = inner.kind();
            let never_nullish = [
                NEW_EXPR,
                ARRAY_EXPR,
                OBJECT_EXPR,
                TEMPLATE_EXPR,
                FUNCTION_EXPR,
                ARROW_FUNCTION,
                CLASS_EXPR,
                THIS_EXPR,
                NON_NULL_EXPR,
            ]
            .contains(&kind)
                || (kind == LITERAL && constant(inner).is_some_and(|c| c != Constant::Null));
            if !never_nullish || recovered(assertion) {
                continue;
            }
            let text = cx.text_of(operand).to_owned();
            let message = if kind == NON_NULL_EXPR {
                "this value is already asserted with `!`, so the second `!` does nothing"
            } else {
                "this value can never be `null` or `undefined`, so the `!` does nothing"
            };
            cx.report(assertion, message)
                .fix(Applicability::Safe, "remove the `!`", vec![replace(assertion, text)])
                .emit();
        }
    }
}
