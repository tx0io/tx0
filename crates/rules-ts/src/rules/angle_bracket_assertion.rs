use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::TYPE_ASSERTION;

use super::info;
use crate::syntax::recovered;

/// `<User>data`: the angle-bracket form of a type assertion cannot be used in `.tsx` files,
/// where it reads as a JSX tag, and it binds differently from `as`, which reads in the order
/// the code runs. `data as User` works everywhere.
///
/// The fix rewrites the assertion to `(data as User)`, in parentheses so that it binds as
/// before, and is safe.
pub(crate) struct AngleBracketAssertion(RuleInfo);

impl AngleBracketAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "angle-bracket-assertion",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a type assertion is written `<T>value` instead of `value as T`",
        ))
    }
}

impl Default for AngleBracketAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AngleBracketAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_ASSERTION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assertion in cx.nodes_of(TYPE_ASSERTION) {
            let (Some(ty), Some(value)) = (assertion.first_child(), assertion.children().nth(1)) else {
                continue;
            };
            if recovered(assertion) {
                continue;
            }
            let text = format!("({} as {})", cx.text_of(value), cx.text_of(ty));
            cx.report(assertion, "write this assertion with `as`")
                .fix(Applicability::Safe, "rewrite with `as`", vec![replace(assertion, text)])
                .emit();
        }
    }
}
