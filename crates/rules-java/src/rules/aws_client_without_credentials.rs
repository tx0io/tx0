use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::aws_client_without_region::client_chain;
use super::info;
use super::support::calls_named;
use super::test_code::imports_from;

/// Without `credentialsProvider(...)`, an AWS SDK client walks the default provider chain:
/// environment, system properties, profile files, container and instance metadata. Naming
/// the provider makes start-up faster and the source of credentials explicit.
///
/// Reported, in files that import `software.amazon.awssdk`, is `build()` on a chain that
/// starts at `builder()` of a class whose name ends in `Client` and does not call
/// `credentialsProvider`.
pub(crate) struct AwsClientWithoutCredentials(RuleInfo);

impl AwsClientWithoutCredentials {
    pub(crate) fn new() -> Self {
        Self(info(
            "aws-client-without-credentials",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "an AWS SDK client is built without a credentials provider, so the default chain searches for credentials on every start",
        ))
    }
}

impl Default for AwsClientWithoutCredentials {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwsClientWithoutCredentials {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "software.amazon.awssdk") {
            return;
        }
        let mut found = Vec::new();
        for (node, _) in calls_named(cx, &["build"]) {
            if client_chain(node).is_some_and(|steps| !steps.iter().any(|s| s == b"credentialsProvider")) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this client searches the default chain for credentials").emit();
        }
    }
}
