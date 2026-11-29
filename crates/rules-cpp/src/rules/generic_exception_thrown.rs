use tx0_cpp::kind::THROW_EXPR;

use crate::cxx::{NamedCall, std_name};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `throw std::exception();` gives handlers nothing to distinguish it by and `what()` returns an
/// implementation-defined text. A specific class, from the standard library or one's own,
/// says what went wrong.
pub(crate) struct GenericExceptionThrown(RuleInfo);

impl GenericExceptionThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "generic-exception-thrown",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "`std::exception` itself is thrown, which carries no message and no type a handler can tell apart",
        ))
    }
}

impl Default for GenericExceptionThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GenericExceptionThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("exception") {
            return;
        }
        for throw in cx.nodes_of(THROW_EXPR) {
            let Some(operand) = throw.first_child().map(unparen) else { continue };
            let Some(call) = NamedCall::of(operand) else { continue };
            if std_name(cx, call.callee, &["exception"]).is_none() {
                continue;
            }
            cx.report(throw, "`std::exception` itself is thrown")
                .note("throw a specific exception class, such as `std::runtime_error` with a message")
                .emit();
        }
    }
}
