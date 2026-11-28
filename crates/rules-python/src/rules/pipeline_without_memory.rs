use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// In a grid search, the steps of a `Pipeline` before the estimator are refitted for every
/// parameter combination even when their own parameters did not change. `memory=` with a
/// cache directory or `joblib.Memory` keeps fitted transformers.
pub(crate) struct PipelineWithoutMemory(RuleInfo);

impl PipelineWithoutMemory {
    pub(crate) fn new() -> Self {
        Self(info(
            "pipeline-without-memory",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a scikit-learn pipeline is built without `memory`, so its transformers are fitted again on every search step",
        ))
    }
}

impl Default for PipelineWithoutMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PipelineWithoutMemory {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("ipeline") {
            return;
        }
        let mut scopes = None;
        for (call, _) in
            calls_named(cx, &mut scopes, &["sklearn.pipeline.Pipeline", "sklearn.pipeline.make_pipeline"])
        {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("memory").is_none() && !args.unpacked {
                cx.report(call, "this pipeline caches no fitted transformers without `memory`").emit();
            }
        }
    }
}
