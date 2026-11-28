use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `throw Exception("not found")` forces callers that want to handle this case to catch every
/// exception. A specific type, from the standard library such as `IllegalArgumentException` or
/// `IllegalStateException`, or an own one, lets them handle exactly it. `require`, `check` and
/// `error` throw the usual ones.
pub(crate) struct GenericExceptionThrown(RuleInfo);

impl GenericExceptionThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "unspecific-exception-raised",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`Exception`, `RuntimeException`, `Throwable` or `Error` is thrown, which callers cannot tell apart",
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
        for node in cx.nodes_of(THROW_EXPR) {
            let Some(call) = node.first_child().map(unparen).and_then(Call::of) else { continue };
            if call.callee.kind() != NAME_REF {
                continue;
            }
            let Some(name) = call.name() else { continue };
            if !matches!(name, "Exception" | "RuntimeException" | "Throwable" | "Error") {
                continue;
            }
            cx.report(
                call.node,
                format!("throwing `{name}` leaves callers no way to catch only this failure"),
            )
            .note("throw a specific exception type")
            .emit();
        }
    }
}
