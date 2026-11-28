use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{DOLLAR_BRACE, INTERPOLATION};
use tx0_rule::{Context, Rule};

use super::info;

/// `"Hello ${name}"`: interpolation with `${` is deprecated since PHP 8.2 and will go
/// away; `{$name}` says the same.
pub(crate) struct DollarBraceInterpolation(RuleInfo);

impl DollarBraceInterpolation {
    pub(crate) fn new() -> Self {
        Self(info(
            "dollar-brace-interpolation",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a string interpolates with the deprecated `${...}` form",
        ))
    }
}

impl Rule for DollarBraceInterpolation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(INTERPOLATION)
            .filter(|i| i.first_token().is_some_and(|t| t.kind() == DOLLAR_BRACE))
            .collect();
        for node in found {
            cx.report(node, "`${...}` interpolation is deprecated").note("write `{$...}` instead").emit();
        }
    }
}
