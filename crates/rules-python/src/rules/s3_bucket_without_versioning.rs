use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named, is_true};

use super::info;

/// Without `versioned=True`, writing an object replaces the old data and deleting it removes it
/// for good, whether by mistake, by a bug or by an attacker. Versioning keeps the previous
/// versions recoverable.
pub(crate) struct S3BucketWithoutVersioning(RuleInfo);

impl S3BucketWithoutVersioning {
    pub(crate) fn new() -> Self {
        Self(info(
            "s3-bucket-without-versioning",
            Tier::Strict,
            Level::Note,
            &["security"],
            "an AWS CDK S3 bucket is defined without versioning, so an overwrite or delete cannot be undone",
        ))
    }
}

impl Default for S3BucketWithoutVersioning {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for S3BucketWithoutVersioning {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws_s3") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["aws_cdk.aws_s3.Bucket"]) {
            let Some(args) = Args::of(call) else { continue };
            if !args.unpacked && !args.keyword("versioned").is_some_and(is_true) {
                cx.report(call, "this bucket keeps no earlier versions of its objects").emit();
            }
        }
    }
}
