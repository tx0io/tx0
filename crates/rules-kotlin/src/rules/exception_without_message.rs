use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `throw IllegalStateException()` reaches the log with a type and a stack trace but no
/// word about what state was wrong. A short message saves the reader a trip to the source.
pub(crate) struct ExceptionWithoutMessage(RuleInfo);

impl ExceptionWithoutMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-without-message",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a standard exception is thrown without a message",
        ))
    }
}

impl Default for ExceptionWithoutMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionWithoutMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(THROW_EXPR) {
            let Some(call) = node.first_child().map(unparen).and_then(Call::of) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(
                name,
                "IllegalStateException"
                    | "IllegalArgumentException"
                    | "RuntimeException"
                    | "Exception"
                    | "UnsupportedOperationException"
                    | "IndexOutOfBoundsException"
                    | "NoSuchElementException"
            ) || call.callee.kind() != NAME_REF
                || call.arg_count() != 0
            {
                continue;
            }
            cx.report(node, format!("`{name}` is thrown without a message")).emit();
        }
    }
}
