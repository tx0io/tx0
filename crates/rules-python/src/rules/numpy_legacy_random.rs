use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, imports_from};

use super::info;

/// The functions of `numpy.random` such as `seed`, `rand` and `randint` share one hidden
/// global state, and `RandomState` is frozen for backward compatibility. A `Generator` made by
/// `numpy.random.default_rng(seed)` is passed around explicitly, uses a better bit generator
/// and keeps independent streams apart.
pub(crate) struct NumpyLegacyRandom(RuleInfo);

impl NumpyLegacyRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "numpy-legacy-random",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "random numbers are drawn from NumPy's legacy global state or a `RandomState` instead of a `Generator`",
        ))
    }
}

impl Default for NumpyLegacyRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NumpyLegacyRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "numpy") {
            return;
        }
        let mut scopes = None;
        let names = [
            "numpy.random.RandomState",
            "numpy.random.seed",
            "numpy.random.rand",
            "numpy.random.randn",
            "numpy.random.randint",
            "numpy.random.random_sample",
            "numpy.random.choice",
            "numpy.random.shuffle",
            "numpy.random.permutation",
            "numpy.random.normal",
            "numpy.random.uniform",
        ];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(callee) = call.first_child() else { continue };
            let short = name.trim_start_matches("numpy.");
            cx.report(
                callee,
                format!("`{short}` uses NumPy's legacy random state; `default_rng` makes a `Generator`"),
            )
            .emit();
        }
    }
}
