use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, news_of};

/// An access key with its secret works for anyone who has it, for as long as it exists.
/// Roles, instance profiles and session credentials expire on their own and are not kept
/// in code or configuration.
///
/// Reported is `AwsBasicCredentials.create` and `new BasicAWSCredentials(...)`.
pub(crate) struct LongTermAwsCredentials(RuleInfo);

impl LongTermAwsCredentials {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-aws-key-pair",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "AWS credentials are built from a fixed access key and secret, which stay valid until someone revokes them",
        ))
    }
}

impl Default for LongTermAwsCredentials {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongTermAwsCredentials {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["create"]) {
            if call.receiver.is_some_and(|r| r.text() == b"AwsBasicCredentials") {
                found.push(node);
            }
        }
        found.extend(news_of(cx, &["BasicAWSCredentials"]));
        found.sort_by_key(|n| n.id());
        for node in found {
            cx.report(node, "these credentials stay valid until revoked").emit();
        }
    }
}
