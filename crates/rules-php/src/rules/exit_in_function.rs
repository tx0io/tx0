use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::EXIT_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::enclosing_function;

/// `exit` or `die` inside a function or method ends the whole request from deep inside
/// the code: callers cannot clean up, tests stop, and the response is cut off. Throwing
/// or returning lets the caller decide. Scripts at the top level of a file are left
/// alone.
pub(crate) struct ExitInFunction(RuleInfo);

impl ExitInFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-in-function",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function ends the whole program with `exit` or `die`",
        ))
    }
}

impl Rule for ExitInFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(EXIT_EXPR).filter(|e| enclosing_function(*e).is_some()).collect();
        for node in found {
            cx.report(node, "this function ends the whole program")
                .note("throw an exception or return, and let the caller decide")
                .emit();
        }
    }
}
