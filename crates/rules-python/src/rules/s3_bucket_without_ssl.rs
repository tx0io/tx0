use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named, is_true};

use super::info;

/// Unless the bucket policy denies requests without TLS, S3 accepts them, and data and
/// credentials can travel unencrypted. `enforce_ssl=True` on `s3.Bucket` adds that policy.
pub(crate) struct S3BucketWithoutSsl(RuleInfo);

impl S3BucketWithoutSsl {
    pub(crate) fn new() -> Self {
        Self(info(
            "s3-bucket-without-ssl",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-319"],
            "an AWS CDK S3 bucket is defined without `enforce_ssl=True`, so its objects can be read and written over plain HTTP",
        ))
    }
}

impl Default for S3BucketWithoutSsl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for S3BucketWithoutSsl {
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
            if !args.unpacked && !args.keyword("enforce_ssl").is_some_and(is_true) {
                cx.report(call, "this bucket accepts requests over plain HTTP without `enforce_ssl=True`")
                    .emit();
            }
        }
    }
}
