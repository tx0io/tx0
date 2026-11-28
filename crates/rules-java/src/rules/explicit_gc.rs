use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `System.gc()` asks for a full garbage collection. The collector knows better when to
/// run, a forced collection can stop every thread for a long time, and with
/// `-XX:+DisableExplicitGC` the call does nothing at all, so code that relies on it behaves
/// differently from one deployment to the next.
pub(crate) struct ExplicitGc(RuleInfo);

impl ExplicitGc {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-gc",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a garbage collection is requested from code",
        ))
    }
}

impl Default for ExplicitGc {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitGc {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = calls_named(cx, &["gc"])
            .into_iter()
            .filter(|(_, call)| {
                call.arg_count() == 0
                    && (receiver_is(&scopes, call, "System")
                        || call
                            .receiver
                            .and_then(|r| Call::of(unparen(r)))
                            .is_some_and(|r| r.named("getRuntime") && receiver_is(&scopes, &r, "Runtime")))
            })
            .map(|(node, _)| node)
            .collect();
        for node in found {
            cx.report(node, "a garbage collection is forced here")
                .note("the collector decides better when to run, and the call may be switched off")
                .emit();
        }
    }
}
