use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// `block_public_access=s3.BlockPublicAccess.BLOCK_ALL` turns on all four of S3's guards
/// against public ACLs and policies. A bucket without it, or with some guards set to false,
/// can be opened by a single misconfigured grant.
pub(crate) struct CdkBucketOpenToPublicGrants(RuleInfo);

impl CdkBucketOpenToPublicGrants {
    pub(crate) fn new() -> Self {
        Self(info(
            "cdk-bucket-open-to-public-grants",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "an AWS CDK S3 bucket does not block public access fully, so a later policy or ACL can make it public",
        ))
    }
}

impl Default for CdkBucketOpenToPublicGrants {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CdkBucketOpenToPublicGrants {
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
            if args.unpacked {
                continue;
            }
            let blocked =
                args.keyword("block_public_access").is_some_and(|v| v.text().ends_with(b"BLOCK_ALL"));
            if !blocked {
                cx.report(call, "public access to this bucket is not blocked with `BLOCK_ALL`").emit();
            }
        }
    }
}
