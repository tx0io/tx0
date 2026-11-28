use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// `train_test_split` without `random_state` and `numpy.random.default_rng()` without a seed
/// take fresh entropy each run, so a model trained or a sample drawn cannot be reproduced. A
/// fixed seed, or one passed in, makes runs repeatable. A split with `shuffle` given is left
/// alone.
pub(crate) struct UnseededRandomness(RuleInfo);

impl UnseededRandomness {
    pub(crate) fn new() -> Self {
        Self(info(
            "unseeded-randomness",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a data split or a NumPy generator is made without a seed, so results differ between runs",
        ))
    }
}

impl Default for UnseededRandomness {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnseededRandomness {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("default_rng") && !cx.text().contains("train_test_split") {
            return;
        }
        let mut scopes = None;
        let names = ["numpy.random.default_rng", "sklearn.model_selection.train_test_split"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked {
                continue;
            }
            let unseeded = if name.ends_with("default_rng") {
                args.positional.is_empty() && args.keywords.is_empty()
            } else {
                args.keyword("random_state").is_none() && args.keyword("shuffle").is_none()
            };
            if unseeded {
                cx.report(call, "without a seed this gives different results on every run").emit();
            }
        }
    }
}
