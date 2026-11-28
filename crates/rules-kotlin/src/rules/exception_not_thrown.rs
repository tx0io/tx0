use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `IllegalStateException("closed")` on a line of its own creates the exception and drops it:
/// the check it was meant to make does nothing. `throw` was forgotten.
pub(crate) struct ExceptionNotThrown(RuleInfo);

impl ExceptionNotThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-not-thrown",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an exception object is built and discarded, and nothing raises it",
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
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || !call.lambdas().is_empty() {
                continue;
            }
            let Some(name) = call.name() else { continue };
            let exception = name.starts_with(|c: char| c.is_ascii_uppercase())
                && (name.ends_with("Exception") || name.ends_with("Error"));
            if !exception || !call.is_statement() {
                continue;
            }
            cx.report(node, format!("`{name}` is created but not thrown")).note("add `throw`").emit();
        }
    }
}
