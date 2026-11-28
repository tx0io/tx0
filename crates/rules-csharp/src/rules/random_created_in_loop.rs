use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};

use crate::syntax::in_loop;
use crate::types::{type_child, type_text};

use super::info;

/// On .NET Framework, `new Random()` seeds from the clock, so instances created within the
/// same few milliseconds produce identical sequences; on every runtime, creating one per
/// round wastes work. One instance created before the loop, or `Random.Shared`, gives
/// independent values.
pub(crate) struct RandomCreatedInLoop(RuleInfo);

impl RandomCreatedInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-created-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `Random` is created inside a loop, so instances made in quick succession may give the same numbers",
        ))
    }
}

impl Default for RandomCreatedInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomCreatedInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Random"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if type_child(new).map(type_text).is_some_and(|t| t == "Random" || t == "System.Random")
                && in_loop(new)
            {
                cx.report(new, "a new `Random` is created on every round of the loop")
                    .note("create it once before the loop")
                    .emit();
            }
        }
    }
}
