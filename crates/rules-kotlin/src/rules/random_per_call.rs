use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Random().nextInt(10)` creates and seeds a new generator for each number. A generator kept
/// in a property, or `kotlin.random.Random`, draws numbers without that cost, and with a
/// better spread than generators seeded close together in time.
pub(crate) struct RandomPerCall(RuleInfo);

impl RandomPerCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-created-per-use",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a `Random` is created to draw a single number",
        ))
    }
}

impl Default for RandomPerCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomPerCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !name.starts_with("next") || call.callee.kind() != DOT_EXPR {
                continue;
            }
            let Some(created) = call.receiver().and_then(Call::of) else { continue };
            if created.callee.kind() != NAME_REF
                || created.name() != Some("Random")
                || created.arg_count() != 0
                || !created.lambdas().is_empty()
            {
                continue;
            }
            cx.report(node, format!("a new `Random` is created for one `{name}()`"))
                .note("keep one generator, or use `kotlin.random.Random`")
                .emit();
        }
    }
}
