use tx0_cpp::kind::FUNCTION_DEF;

use crate::cxx::{body, escaping_throw, function_declarator, is_noexcept};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// An exception that leaves a `noexcept` function does not reach any handler: the program ends
/// with `std::terminate`. A `throw` inside a `try` block of the function, or in a lambda, does
/// not count.
pub(crate) struct ThrowInNoexcept(RuleInfo);

impl ThrowInNoexcept {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-noexcept",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a function declared `noexcept` throws an exception that leaves it, which calls `std::terminate`",
        ))
    }
}

impl Default for ThrowInNoexcept {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInNoexcept {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("noexcept") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = function_declarator(def) else { continue };
            if !is_noexcept(declarator) {
                continue;
            }
            let Some(body) = body(def) else { continue };
            let Some(throw) = escaping_throw(body) else { continue };
            cx.report(throw, "this exception leaves a `noexcept` function, which calls `std::terminate`")
                .note("remove `noexcept`, or handle the failure inside the function")
                .emit();
        }
    }
}
