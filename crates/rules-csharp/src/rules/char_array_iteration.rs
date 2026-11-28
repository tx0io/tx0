use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::FOREACH_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, unparen};

use super::info;

/// `foreach (var c in text.ToCharArray())` copies the whole string before the loop starts;
/// `foreach (var c in text)` iterates the characters in place.
pub(crate) struct CharArrayIteration(RuleInfo);

impl CharArrayIteration {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-array-iteration",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a string is copied into a `char` array only to be iterated",
        ))
    }
}

impl Default for CharArrayIteration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharArrayIteration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["ToCharArray"]) {
            return;
        }
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(source) = stmt
                .children()
                .filter(|c| c.kind() != tx0_csharp::kind::NAME)
                .find(|c| Call::of(unparen(*c)).is_some())
            else {
                continue;
            };
            let Some(call) = Call::of(unparen(source)) else { continue };
            if call.named("ToCharArray") && call.arg_count() == 0 {
                cx.report(call.node, "the string is copied into an array only to be iterated").emit();
            }
        }
    }
}
