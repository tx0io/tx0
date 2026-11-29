use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::std_calls;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::runtime_error("bad input");` builds the exception and destroys it at the end of the
/// statement; execution continues as if nothing happened. The statement is missing `throw`.
pub(crate) struct ExceptionNotThrown(RuleInfo);

impl ExceptionNotThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-not-thrown",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an exception object is constructed as a statement of its own and dropped, where `throw` was probably meant",
        ))
    }
}

impl Default for ExceptionNotThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionNotThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = [
            "exception",
            "runtime_error",
            "logic_error",
            "invalid_argument",
            "out_of_range",
            "length_error",
            "domain_error",
            "range_error",
            "overflow_error",
            "underflow_error",
            "system_error",
            "bad_alloc",
        ];
        for (call, name) in std_calls(cx, &names) {
            if call.call.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            cx.report(call.call, format!("a `std::{name}` is made and dropped without being thrown"))
                .note("add `throw` in front of it")
                .emit();
        }
    }
}
