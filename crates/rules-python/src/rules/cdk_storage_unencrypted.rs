use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, Keyword, calls_named, keyword_constant};

use super::info;

/// EBS volumes and RDS instances are unencrypted unless asked; EFS file systems, RDS clusters
/// and SQS queues can be told to be; `OpenSearch` domains need `encryption_at_rest`; SNS topics
/// and `SageMaker` notebooks encrypt only with a key given. Data on disk, in snapshots and in
/// backups is then readable by anyone who gets hold of the storage.
pub(crate) struct CdkStorageUnencrypted(RuleInfo);

impl CdkStorageUnencrypted {
    pub(crate) fn new() -> Self {
        Self(info(
            "cdk-storage-unencrypted",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-311"],
            "an AWS CDK volume, database, file system, domain, topic, queue or notebook stores data without encryption at rest",
        ))
    }
}

impl Default for CdkStorageUnencrypted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CdkStorageUnencrypted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws_cdk") {
            return;
        }
        let names = [
            "aws_cdk.aws_ec2.Volume",
            "aws_cdk.aws_rds.DatabaseInstance",
            "aws_cdk.aws_rds.DatabaseCluster",
            "aws_cdk.aws_efs.FileSystem",
            "aws_cdk.aws_opensearchservice.Domain",
            "aws_cdk.aws_sns.Topic",
            "aws_cdk.aws_sqs.Queue",
            "aws_cdk.aws_sagemaker.CfnNotebookInstance",
        ];
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked {
                continue;
            }
            let off = |k: &str| args.keyword(k).is_some_and(|v| keyword_constant(v) == Some(Keyword::False));
            let on = |k: &str| args.keyword(k).is_some_and(|v| keyword_constant(v) == Some(Keyword::True));
            let unencrypted = match name.rsplit('.').next().unwrap_or("") {
                "Volume" => !on("encrypted"),
                "DatabaseInstance" => {
                    !on("storage_encrypted") && args.keyword("storage_encryption_key").is_none()
                }
                "DatabaseCluster" => off("storage_encrypted"),
                "FileSystem" => off("encrypted"),
                "Domain" => args
                    .keyword("encryption_at_rest")
                    .is_none_or(|v: SyntaxNode<'_>| v.text().windows(13).any(|w| w == b"enabled=False")),
                "Topic" => args.keyword("master_key").is_none(),
                "Queue" => args.keyword("encryption").is_some_and(|v| v.text().ends_with(b"UNENCRYPTED")),
                "CfnNotebookInstance" => args.keyword("kms_key_id").is_none(),
                _ => false,
            };
            if unencrypted {
                cx.report(call, "this resource keeps its data unencrypted at rest").emit();
            }
        }
    }
}
