use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{LIST_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::unparen;

use super::info;

/// With no parameter sets, pytest skips the test and reports it as skipped with a note about
/// an empty parameter set, or fails depending on configuration; either way the test checks
/// nothing. Usually the list was filtered or generated empty by mistake.
pub(crate) struct ParametrizeWithoutCases(RuleInfo);

impl ParametrizeWithoutCases {
    pub(crate) fn new() -> Self {
        Self(info(
            "parametrize-without-cases",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`pytest.mark.parametrize` is given an empty list of cases, so the test never runs",
        ))
    }
}

impl Default for ParametrizeWithoutCases {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParametrizeWithoutCases {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("parametrize") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["pytest.mark.parametrize"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(values) = args.get(1, "argvalues").map(unparen) else { continue };
            if (values.kind() == LIST_EXPR || values.kind() == TUPLE_EXPR) && values.first_child().is_none() {
                cx.report(values, "with no cases, this parametrized test never runs").emit();
            }
        }
    }
}
