use tx0_cpp::kind::{DESTRUCTOR_NAME, FUNCTION_DEF};

use crate::cxx::{body, declarator_name, escaping_throw, function_declarator, is_noexcept_false, last_name};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Destructors are `noexcept` unless declared otherwise, so an exception that leaves one calls
/// `std::terminate`; during unwinding for another exception it would end the program anyway.
/// A `throw` inside a `try` block of the destructor, or in a lambda, does not count.
pub(crate) struct ThrowInDestructor(RuleInfo);

impl ThrowInDestructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-destructor",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a destructor throws an exception that leaves it, which ends the program since destructors are `noexcept`",
        ))
    }
}

impl Default for ThrowInDestructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInDestructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("throw") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = function_declarator(def) else { continue };
            let destructor = declarator_name(declarator)
                .is_some_and(|n| n.kind() == DESTRUCTOR_NAME || last_name(n).is_some_and(|(_, d)| d));
            if !destructor || is_noexcept_false(declarator) {
                continue;
            }
            let Some(body) = body(def) else { continue };
            let Some(throw) = escaping_throw(body) else { continue };
            cx.report(throw, "this exception leaves a destructor, which calls `std::terminate`")
                .note("report the failure another way, or catch the exception inside the destructor")
                .emit();
        }
    }
}
