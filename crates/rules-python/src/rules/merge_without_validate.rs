use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// A merge on keys that are unexpectedly duplicated on one side returns more rows than either
/// input, without any error. `validate="one_to_one"`, `"one_to_many"` or `"many_to_one"` makes
/// pandas check the relationship the code assumes.
pub(crate) struct MergeWithoutValidate(RuleInfo);

impl MergeWithoutValidate {
    pub(crate) fn new() -> Self {
        Self(info(
            "merge-without-validate",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`pandas.merge` is called without `validate`, so duplicate keys multiply rows silently",
        ))
    }
}

impl Default for MergeWithoutValidate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MergeWithoutValidate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("merge") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["pandas.merge"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("validate").is_none() && !args.unpacked {
                cx.report(call, "this merge does not say which key relationship it expects with `validate`")
                    .emit();
            }
        }
    }
}
