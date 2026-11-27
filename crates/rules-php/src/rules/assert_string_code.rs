use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{HEREDOC, INTERPOLATED_STRING};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, string_value, unparen};

/// `assert('$x > 0')`: a string given to `assert` was evaluated as PHP code. PHP 8 no
/// longer does that and treats the string as a value that is always true, so the
/// assertion checks nothing. The condition belongs in the call as an expression.
pub(crate) struct AssertStringCode(RuleInfo);

impl AssertStringCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-string-code",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`assert` is given its condition as a string of code",
        ))
    }
}

impl Rule for AssertStringCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| c.name() == "assert").collect();
        for call in found {
            let Some(arg) = call.arg(0) else { continue };
            let string = string_value(arg).is_some_and(|s| !s.trim().is_empty())
                || matches!(unparen(arg).kind(), INTERPOLATED_STRING | HEREDOC);
            if !string {
                continue;
            }
            cx.report(arg, "`assert` is given a string")
                .note("PHP 8 does not evaluate it, and a non-empty string is always true; pass the condition itself")
                .emit();
        }
    }
}
