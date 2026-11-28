use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `atoi("abc")` and `atoi("99999999999")` give 0 and an undefined value without saying
/// that anything went wrong. `strtol` and `strtod` report where parsing stopped and set
/// `errno` on overflow.
pub(crate) struct UncheckedNumberParse(RuleInfo);

impl UncheckedNumberParse {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-number-parse",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a number is parsed with `atoi` or `atof`, which cannot report invalid input",
        ))
    }
}

impl Default for UncheckedNumberParse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedNumberParse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["atoi", "atol", "atoll", "atof"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"atoi", b"atol", b"atoll", b"atof"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.callee,
                format!("`{name}` cannot report input that is not a number or out of range"),
            )
            .note("use `strtol` or `strtod` and check where parsing stopped")
            .emit();
        }
    }
}
