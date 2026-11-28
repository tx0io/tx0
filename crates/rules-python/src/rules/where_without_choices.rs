use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// With one argument `numpy.where(cond)` returns the indices where `cond` is true, the same as
/// `numpy.nonzero(cond)`; the three-argument form chooses between two arrays. Calling
/// `nonzero` says which of the two is meant.
pub(crate) struct WhereWithoutChoices(RuleInfo);

impl WhereWithoutChoices {
    pub(crate) fn new() -> Self {
        Self(info(
            "where-without-choices",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`numpy.where` is called with only a condition, which makes it `numpy.nonzero` under another name",
        ))
    }
}

impl Default for WhereWithoutChoices {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WhereWithoutChoices {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("where") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["numpy.where"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.positional.len() == 1 && args.keywords.is_empty() && !args.unpacked {
                cx.report(call, "`where` with only a condition returns indices like `nonzero`").emit();
            }
        }
    }
}
