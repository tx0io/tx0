use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NEW_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// Messages waiting in topics and queues, and the data on notebook volumes, can include
/// personal data and credentials. Encrypting them with a KMS key keeps them unreadable to
/// anyone with access to the underlying storage.
///
/// Reported are, in files that use the CDK, SNS `Topic` without `masterKey` and `CfnTopic`
/// without `kmsMasterKeyId`, SQS `Queue` with `encryption: QueueEncryption.UNENCRYPTED` and
/// `CfnQueue` with `sqsManagedSseEnabled: false`, and `SageMaker` `CfnNotebookInstance` without
/// `kmsKeyId`.
pub(crate) struct UnencryptedMessaging(RuleInfo);

impl UnencryptedMessaging {
    pub(crate) fn new() -> Self {
        Self(info(
            "unencrypted-messaging",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "an SNS topic, SQS queue or SageMaker notebook is defined without encryption at rest",
        ))
    }
}

impl Default for UnencryptedMessaging {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnencryptedMessaging {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") {
            return;
        }
        for construct in cx.nodes_of(NEW_EXPR) {
            let Some(name) = crate::syntax::callee_name(construct) else { continue };
            let props = calls::args(construct).get(2).copied();
            if props
                .is_some_and(|p| p.kind() != OBJECT_EXPR || p.children().any(|c| c.kind() == SPREAD_ELEMENT))
            {
                continue;
            }
            let has = |key: &str| props.and_then(|p| calls::property(p, key)).is_some();
            let unencrypted = match name {
                "Topic" => !has("masterKey"),
                "CfnTopic" => !has("kmsMasterKeyId"),
                "CfnNotebookInstance" => !has("kmsKeyId"),
                "Queue" => props
                    .and_then(|p| calls::property(p, "encryption"))
                    .is_some_and(|v| v.last_token().is_some_and(|t| t.text() == b"UNENCRYPTED")),
                "CfnQueue" => props
                    .and_then(|p| calls::property(p, "sqsManagedSseEnabled"))
                    .is_some_and(|v| constant(v) == Some(Constant::Bool(false))),
                _ => continue,
            };
            if unencrypted {
                cx.report(construct, "this resource keeps its data without encryption at rest").emit();
            }
        }
    }
}
