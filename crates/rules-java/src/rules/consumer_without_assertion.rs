use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::LAMBDA_EXPR;

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `satisfies`, `allSatisfy` and their kin pass when the consumer returns without
/// throwing. A consumer that only computes or calls a method returning a boolean checks
/// nothing.
///
/// Reported is a lambda passed to `satisfies`, `allSatisfy`, `anySatisfy`, `noneSatisfy`,
/// `satisfiesExactly` or `hasOnlyOneElementSatisfying` whose body calls nothing whose name
/// starts with `assert`, `fail`, `verify` or `check`.
pub(crate) struct ConsumerWithoutAssertion(RuleInfo);

impl ConsumerWithoutAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "consumer-without-assertion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an AssertJ assertion takes a consumer that asserts nothing, so it passes whatever the elements are",
        ))
    }
}

impl Default for ConsumerWithoutAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsumerWithoutAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (_, call) in calls_named(
            cx,
            &[
                "satisfies",
                "allSatisfy",
                "anySatisfy",
                "noneSatisfy",
                "satisfiesExactly",
                "hasOnlyOneElementSatisfying",
            ],
        ) {
            for lambda in call.arguments().map(unparen).filter(|a| a.kind() == LAMBDA_EXPR) {
                let asserts = lambda.descendants().filter_map(Call::of).any(|c| {
                    let name = c.name.text();
                    name.starts_with(b"assert")
                        || name.starts_with(b"fail")
                        || name.starts_with(b"verify")
                        || name.starts_with(b"check")
                        || name.starts_with(b"expect")
                });
                if !asserts {
                    found.push(lambda);
                }
            }
        }
        for lambda in found {
            cx.report(lambda, "this consumer asserts nothing, so the assertion always passes").emit();
        }
    }
}
