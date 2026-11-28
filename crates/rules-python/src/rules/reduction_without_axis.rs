use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// `tf.reduce_sum`, `reduce_mean` and the other reductions collapse all dimensions to a scalar
/// when no axis is given. That is right sometimes, but a batch dimension reduced away by
/// accident gives plausible numbers; naming the axis says which was meant.
pub(crate) struct ReductionWithoutAxis(RuleInfo);

impl ReductionWithoutAxis {
    pub(crate) fn new() -> Self {
        Self(info(
            "reduction-without-axis",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a TensorFlow reduction is called without `axis`, so it reduces over every dimension",
        ))
    }
}

impl Default for ReductionWithoutAxis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReductionWithoutAxis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("reduce_") {
            return;
        }
        let mut names = Vec::new();
        for op in ["sum", "mean", "max", "min", "prod", "all", "any", "std", "variance", "logsumexp"] {
            names.push(format!("tensorflow.reduce_{op}"));
            names.push(format!("tensorflow.math.reduce_{op}"));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if args.get(1, "axis").is_none() && !args.unpacked {
                cx.report(call, "without `axis` this reduction collapses every dimension").emit();
            }
        }
    }
}
