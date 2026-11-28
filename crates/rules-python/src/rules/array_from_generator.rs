use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::GENERATOR_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// `NumPy` does not iterate a generator to build an array: `numpy.array(x for x in xs)` wraps
/// the generator object itself in an array of shape `()`. A list comprehension, or
/// `numpy.fromiter` with a dtype, builds the array of items that was meant.
pub(crate) struct ArrayFromGenerator(RuleInfo);

impl ArrayFromGenerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-from-generator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`numpy.array` is given a generator, which makes a zero-dimensional object array instead of an array of the items",
        ))
    }
}

impl Default for ArrayFromGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayFromGenerator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("array") {
            return;
        }
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["numpy.array", "numpy.asarray"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.positional.first().is_some_and(|a| a.kind() == GENERATOR_EXPR) {
                let short = name.trim_start_matches("numpy.");
                cx.report(
                    call,
                    format!("`{short}` wraps the generator object in a 0-d array instead of its items"),
                )
                .emit();
            }
        }
    }
}
