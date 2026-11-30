use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `Math.max(low, Math.min(value, high))` keeps a value in a range, but the reader has to
/// work out which bound is which. `Math.clamp(value, low, high)`, since Java 21, names the
/// value and its bounds, and rejects bounds in the wrong order.
///
/// Reported is a call of `Math.max` with a call of `Math.min` as one of its two arguments,
/// or the other way around.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 21 are left alone.
pub(crate) struct ManualClamp(RuleInfo);

impl ManualClamp {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-clamp",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is limited to a range with nested `Math.min` and `Math.max`, which `Math.clamp` says in one call",
        ))
    }
}

impl Default for ManualClamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualClamp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `Math.clamp` came with Java 21.
        if crate::version::before(cx, 21) {
            return;
        }
        let math = |c: &Call<'_>| {
            c.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"Math")
        };
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["max", "min"]) {
            if !math(&call) || call.arg_count() != 2 {
                continue;
            }
            let other = if call.named("max") { "min" } else { "max" };
            let nested = call
                .arguments()
                .filter_map(|a| Call::of(unparen(a)))
                .any(|inner| inner.named(other) && math(&inner) && inner.arg_count() == 2);
            if nested {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`Math.clamp` limits a value to a range in one call").emit();
        }
    }
}
