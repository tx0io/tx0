use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Coroutines are cancelled by throwing `CancellationException` at their next suspension. A
/// `catch (e: CancellationException)` block that does not throw again makes the coroutine carry
/// on as if it had not been cancelled, and its parent may wait for it forever. The coroutines
/// guide asks for cancellation exceptions to be rethrown.
///
/// Reported when the block contains no `throw` at all.
pub(crate) struct SwallowedCancellation(RuleInfo);

impl SwallowedCancellation {
    pub(crate) fn new() -> Self {
        Self(info(
            "swallowed-cancellation",
            Tier::Strict,
            Level::Warning,
            &["bug", "concurrency"],
            "a `CancellationException` is caught and not thrown again, so the coroutine keeps running",
        ))
    }
}

impl Default for SwallowedCancellation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwallowedCancellation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM) else { continue };
            let Some(ty) = declared_type(param) else { continue };
            if type_name(ty) != Some("CancellationException") {
                continue;
            }
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.descendants().any(|n| n.kind() == THROW_EXPR) || recovered(block) {
                continue;
            }
            cx.report(ty, "a `CancellationException` is caught and not thrown again")
                .note("rethrow it, or the coroutine goes on after it was cancelled")
                .emit();
        }
    }
}
