use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BANG, NON_NULL_EXPR};

use super::info;
use crate::syntax::{recovered, token_span};

/// `user!.name`: a non-null assertion tells the compiler that a value is not `null` or
/// `undefined` without checking it. When the claim is wrong, the code fails at run time
/// at a place the types said was safe. A check, a default with `??` or optional chaining
/// handles the case instead.
///
/// Every `!` assertion is reported; code where a value is known to be set by other means
/// uses them on purpose, which is why the rule is strict.
pub(crate) struct UncheckedBang(RuleInfo);

impl UncheckedBang {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-bang",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `!` claims without a check that a value is neither `null` nor `undefined`",
        ))
    }
}

impl Default for UncheckedBang {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedBang {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NON_NULL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assertion in cx.nodes_of(NON_NULL_EXPR) {
            let Some(bang) = assertion.child_token(BANG) else { continue };
            if recovered(assertion) {
                continue;
            }
            cx.report_span(
                token_span(bang),
                crate::symbol(assertion),
                "this `!` asserts a value is set without checking",
            )
            .emit();
        }
    }
}
