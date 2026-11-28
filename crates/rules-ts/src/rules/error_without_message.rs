use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, callee};

/// An error's message is what appears in logs and reports. Without one, the reader has
/// only the stack trace to guess what went wrong.
///
/// Reported are `new Error()` and the built-in error types, called or constructed without
/// arguments.
pub(crate) struct ErrorWithoutMessage(RuleInfo);

impl ErrorWithoutMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-without-message",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`new Error()` gets no text that explains the failure",
        ))
    }
}

impl Default for ErrorWithoutMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorWithoutMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Error(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(NEW_EXPR).chain(cx.nodes_of(CALL_EXPR)) {
            let Some(target) = callee(expr) else { continue };
            let Some(global) = scopes.global(target) else { continue };
            if matches!(
                global,
                "Error"
                    | "TypeError"
                    | "RangeError"
                    | "SyntaxError"
                    | "ReferenceError"
                    | "EvalError"
                    | "URIError"
            ) && arguments(expr).is_empty()
            {
                cx.report(expr, format!("this `{global}` has no message")).emit();
            }
        }
    }
}
