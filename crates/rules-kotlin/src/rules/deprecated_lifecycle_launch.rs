use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `lifecycleScope.launchWhenStarted { flow.collect { ... } }` suspends the coroutine while the
/// lifecycle is below the state, but keeps the flow's producer running, so work and resources
/// go on in the background. The Android lifecycle library deprecates these functions in favor
/// of `repeatOnLifecycle`, which cancels and restarts the work.
pub(crate) struct DeprecatedLifecycleLaunch(RuleInfo);

impl DeprecatedLifecycleLaunch {
    pub(crate) fn new() -> Self {
        Self(info(
            "lifecycle-launch-when",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android"],
            "`launchWhenStarted` and its kind pause a coroutine instead of cancelling it",
        ))
    }
}

impl Default for DeprecatedLifecycleLaunch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedLifecycleLaunch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "launchWhenStarted" | "launchWhenResumed" | "launchWhenCreated")
                || call.lambdas().is_empty()
            {
                continue;
            }
            cx.report(call.callee, format!("`{name}` keeps the work running while the lifecycle is paused"))
                .note("use `repeatOnLifecycle` inside `launch`")
                .emit();
        }
    }
}
