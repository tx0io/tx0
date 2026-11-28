use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, is_string_literal};

/// `Region.of("us-east-1")` and `withRegion("eu-west-1")` fix the region in the code and
/// accept any misspelling. Configuration, or the region constants, keep it changeable and
/// checked by the compiler.
///
/// Reported is a string literal given to `Region.of`, `Regions.fromName` or `withRegion`.
pub(crate) struct HardcodedRegionName(RuleInfo);

impl HardcodedRegionName {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-region-name",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an AWS region is given as a string literal, which ties the code to one region and is not checked until run time",
        ))
    }
}

impl Default for HardcodedRegionName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedRegionName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["of", "fromName", "withRegion"]) {
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            let fits = (call.named("of") && receiver == b"Region")
                || (call.named("fromName") && receiver == b"Regions")
                || call.named("withRegion");
            if fits && call.arg_count() == 1 && call.arguments().next().is_some_and(is_string_literal) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this region is written as a string").emit();
        }
    }
}
