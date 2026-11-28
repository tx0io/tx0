use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named, is_constant_string};

use super::info;

/// The options of `pytest.fixture`, such as `scope`, `params` and `autouse`, are keyword-only;
/// `@pytest.fixture("module")` was deprecated and raises `TypeError` in current pytest. The
/// first positional argument is reserved for the decorated function.
pub(crate) struct FixturePositionalOptions(RuleInfo);

impl FixturePositionalOptions {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixture-positional-options",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`pytest.fixture` is given its scope as a positional string, which pytest 8 no longer accepts",
        ))
    }
}

impl Default for FixturePositionalOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixturePositionalOptions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("fixture(") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["pytest.fixture"]) {
            let Some(args) = Args::of(call) else { continue };
            if let Some(first) = args.positional.first().filter(|a| is_constant_string(**a)) {
                cx.report(*first, "fixture options are keyword-only; write `scope=` and the like").emit();
            }
        }
    }
}
