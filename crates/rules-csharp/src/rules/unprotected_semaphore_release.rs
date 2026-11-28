use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::FINALLY_CLAUSE;
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named, enclosing_body};
use crate::types::type_of;

use super::info;

/// After `await gate.WaitAsync()`, an exception thrown before `gate.Release()` leaves the
/// semaphore taken for good, and every later caller waits forever. Releasing in a `finally`
/// whose `try` follows the wait guarantees the release. The rule reports `Release()` on a
/// variable declared as `SemaphoreSlim` or `Semaphore` when the same method waits on it and
/// no `finally` block of the method releases it.
pub(crate) struct UnprotectedSemaphoreRelease(RuleInfo);

impl UnprotectedSemaphoreRelease {
    pub(crate) fn new() -> Self {
        Self(info(
            "unprotected-semaphore-release",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a semaphore is released outside a `finally` block, so an exception between wait and release keeps it taken",
        ))
    }
}

impl Default for UnprotectedSemaphoreRelease {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnprotectedSemaphoreRelease {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Release"]) {
            let Some(receiver) = call.receiver else { continue };
            if !matches!(type_of(receiver).as_deref(), Some("SemaphoreSlim" | "Semaphore")) {
                continue;
            }
            if call.node.ancestors().any(|a| a.kind() == FINALLY_CLAUSE) {
                continue;
            }
            let Some(body) = enclosing_body(call.node) else { continue };
            let same = |c: &Call<'_>| c.receiver.is_some_and(|r| r.text() == receiver.text());
            let waits = body
                .descendants()
                .filter_map(Call::of)
                .any(|c| (c.named("WaitAsync") || c.named("Wait")) && same(&c));
            let released_in_finally = body
                .descendants()
                .filter(|n| n.kind() == FINALLY_CLAUSE)
                .flat_map(tx0_syntax::SyntaxNode::descendants)
                .filter_map(Call::of)
                .any(|c| c.named("Release") && same(&c));
            if waits && !released_in_finally {
                cx.report(call.node, "the semaphore is released outside `finally`")
                    .note("release it in a `finally` after the wait")
                    .emit();
            }
        }
    }
}
