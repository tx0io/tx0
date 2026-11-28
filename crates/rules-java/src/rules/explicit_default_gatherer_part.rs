use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `Gatherer.of` and `Gatherer.ofSequential` have overloads without an initializer or a
/// finisher. Passing `Gatherer.defaultInitializer()`, `defaultCombiner()` or
/// `defaultFinisher()` to the longer ones spells out what the shorter ones do, and a
/// gatherer whose combiner is the default is sequential, as `ofSequential` says.
///
/// Reported is such an argument to `Gatherer.of` or `Gatherer.ofSequential`.
pub(crate) struct ExplicitDefaultGathererPart(RuleInfo);

impl ExplicitDefaultGathererPart {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-default-gatherer-part",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a gatherer is built with an explicit default initializer, combiner or finisher, which a shorter factory method leaves out",
        ))
    }
}

impl Default for ExplicitDefaultGathererPart {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitDefaultGathererPart {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["of", "ofSequential"]) {
            let gatherer = call
                .receiver
                .is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"Gatherer");
            if !gatherer {
                continue;
            }
            for arg in call.arguments() {
                let Some(inner) = Call::of(unparen(arg)) else { continue };
                let default = ["defaultInitializer", "defaultCombiner", "defaultFinisher"]
                    .iter()
                    .any(|n| inner.named(n));
                if default && inner.arg_count() == 0 {
                    found.push(arg);
                }
            }
        }
        for arg in found {
            cx.report(arg, "this default part can be left to a shorter factory method").emit();
        }
    }
}
