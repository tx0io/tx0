use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use super::test_code::imports_from;
use crate::syntax::{Call, unparen};

/// Without `region(...)`, an AWS SDK client searches environment variables, system
/// properties, profile files and the instance metadata for one, which costs start-up time
/// and makes the region depend on where the code runs.
///
/// Reported, in files that import `software.amazon.awssdk`, is `build()` on a chain that
/// starts at `builder()` of a class whose name ends in `Client` and does not call `region`,
/// and `create()` of such a class.
pub(crate) struct AwsClientWithoutRegion(RuleInfo);

impl AwsClientWithoutRegion {
    pub(crate) fn new() -> Self {
        Self(info(
            "aws-client-without-region",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "an AWS SDK client is built without a region, so the region is looked up from the environment on every start",
        ))
    }
}

impl Default for AwsClientWithoutRegion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwsClientWithoutRegion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "software.amazon.awssdk") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["build", "create"]) {
            if call.named("create") {
                if call.arg_count() == 0 && call.receiver.is_some_and(|r| r.text().ends_with(b"Client")) {
                    found.push(node);
                }
                continue;
            }
            if client_chain(node).is_some_and(|steps| !steps.iter().any(|s| s == b"region")) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this client looks up its region from the environment").emit();
        }
    }
}

/// The names of the calls of a chain that ends in `build()` and starts at
/// `SomethingClient.builder()`, or `None` for another chain.
pub(crate) fn client_chain(build: SyntaxNode<'_>) -> Option<Vec<Vec<u8>>> {
    let call = Call::of(build)?;
    let mut steps = Vec::new();
    let mut current = call.receiver.map(unparen);
    while let Some(expr) = current {
        let inner = Call::of(expr)?;
        if inner.named("builder") {
            let client = inner.receiver.is_some_and(|r| r.text().ends_with(b"Client"));
            return client.then_some(steps);
        }
        steps.push(inner.name.text().to_vec());
        current = inner.receiver.map(unparen);
    }
    None
}
